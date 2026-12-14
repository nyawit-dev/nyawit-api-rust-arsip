//! Dialog Pengaturan: seksi Umum / Jaringan / Script & Keybindings /
//! Cache / Tentang, semua terhubung ke model `Settings` persisten
//! (folder data akar). Chip seksi dibungkus baris horizontal agar
//! tidak melebar penuh; kontrol memakai `Switch` komponen `ui`.
use super::*;

use domain::models::{ClientCert, ProxyMode};
use domain::scripting::ScriptMode;

impl Shell {
    /// Buka pengaturan pada seksi tertentu; model input disinkronkan
    /// dari `settings` agar tidak basi.
    pub(crate) fn open_settings(&mut self, section: &str, cx: &mut Context<Self>) {
        self.sync_settings_inputs();
        self.settings_model
            .update(SettingsIntent::OpenSection(match section {
                "jaringan" => "jaringan",
                "script" => "script",
                "cache" => "cache",
                "tentang" => "tentang",
                _ => "umum",
            }));
        self.navigator.push(SettingsScreen::identity().route);
        self.overlay = Overlay::Settings;
        cx.notify();
    }

    pub(crate) fn sync_settings_inputs(&mut self) {
        let s = self.settings.clone();
        self.set_timeout.set_value(s.timeout_secs.to_string());
        self.set_proxy_url.set_value(s.proxy_url);
        self.set_proxy_bypass.set_value(s.proxy_bypass);
        self.set_proxy_pac.set_value(s.proxy_pac_url);
        self.set_ca_path.set_value(s.custom_ca_path);
        self.set_auto_save_delay
            .set_value(s.auto_save_delay_secs.to_string());
        self.set_font_size.set_value(s.font_size.to_string());
        self.set_zoom.set_value(s.zoom_percent.to_string());
        self.set_script_timeout
            .set_value(s.script_timeout_secs.to_string());
        self.set_keybindings
            .set_value(domain::actions::keybindings_to_text(
                &domain::actions::effective_keybindings(&s.keybindings),
            ));
    }

    /// Terapkan input teks pengaturan yang sedang disunting.
    /// Dipanggil tiap ketikan pada field pengaturan.
    pub(crate) fn apply_settings_input(&mut self, field: FocusField) {
        match field {
            FocusField::SetTimeout => {
                if let Ok(value) = self.set_timeout.value().trim().parse::<u64>() {
                    self.settings.timeout_secs = value.clamp(1, 3600);
                }
            }
            FocusField::SetProxyUrl => {
                self.settings.proxy_url = self.set_proxy_url.value().trim().to_string();
            }
            FocusField::SetProxyBypass => {
                self.settings.proxy_bypass = self.set_proxy_bypass.value().trim().to_string();
            }
            FocusField::SetProxyPac => {
                self.settings.proxy_pac_url = self.set_proxy_pac.value().trim().to_string();
            }
            FocusField::SetCaPath => {
                self.settings.custom_ca_path = self.set_ca_path.value().trim().to_string();
            }
            FocusField::SetAutoSaveDelay => {
                if let Ok(value) = self.set_auto_save_delay.value().trim().parse::<u64>() {
                    self.settings.auto_save_delay_secs = value.clamp(1, 3600);
                }
            }
            FocusField::SetFontSize => {
                // Hanya nilai dalam rentang yang diterapkan, agar
                // ketikan parsial ("1" menuju "18") tidak membuat
                // tema melompat live ke batas bawah.
                if let Ok(value) = self.set_font_size.value().trim().parse::<u16>() {
                    if (10..=24).contains(&value) {
                        self.settings.font_size = value;
                        self.refresh_theme();
                    }
                }
            }
            FocusField::SetZoom => {
                if let Ok(value) = self.set_zoom.value().trim().parse::<u16>() {
                    if (50..=200).contains(&value) {
                        self.settings.zoom_percent = value;
                        self.refresh_theme();
                    }
                }
            }
            FocusField::SetScriptTimeout => {
                if let Ok(value) = self.set_script_timeout.value().trim().parse::<u64>() {
                    self.settings.script_timeout_secs = value.clamp(1, 300);
                }
            }
            _ => return,
        }
        self.persist_settings();
    }

    pub(crate) fn apply_keybindings_text(&mut self, cx: &mut Context<Self>) {
        match domain::actions::parse_keybindings_text(self.set_keybindings.value()) {
            Ok(bindings) => {
                let conflicts = domain::actions::keybinding_conflicts(&bindings);
                self.settings.keybindings = bindings;
                self.persist_settings();
                self.status = if conflicts.is_empty() {
                    "Keybindings disimpan".to_string()
                } else {
                    format!(
                        "Keybindings disimpan, konflik chord: {}",
                        conflicts.join(", ")
                    )
                };
            }
            Err(error) => self.status = format!("Keybindings tidak valid: {error}"),
        }
        cx.notify();
    }
}

fn section_chips(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(theme.spacing.sm));
    for (section, label) in [
        ("umum", "Umum"),
        ("jaringan", "Jaringan"),
        ("script", "Script & Keybindings"),
        ("cache", "Cache"),
        ("tentang", "Tentang"),
    ] {
        row = row.child(
            Chip::new(format!("set-{section}"), label)
                .selected(shell.settings_model.section == section)
                .on_click(click(entity, move |shell, cx| {
                    shell
                        .settings_model
                        .update(SettingsIntent::OpenSection(section));
                    cx.notify();
                })),
        );
    }
    row.into_any_element()
}

fn labeled(
    shell: &Shell,
    entity: &Entity<Shell>,
    label: &'static str,
    field: FocusField,
    model: TextFieldModel,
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
                .w(px(170.0))
                .text_size(px(theme.type_scale.small))
                .text_color(theme.colors.text_secondary)
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(text_field(
            shell,
            entity,
            format!("set-field-{field:?}"),
            model,
            field,
            placeholder,
            true,
        )))
        .into_any_element()
}

fn switch_row(
    entity: &Entity<Shell>,
    id: &'static str,
    label: &'static str,
    checked: bool,
    toggle: impl Fn(&mut Shell) + 'static,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(
            Switch::new(id)
                .label(label)
                .checked(checked)
                .on_click(click(entity, move |shell, cx| {
                    toggle(shell);
                    shell.persist_settings();
                    cx.notify();
                })),
        )
        .into_any_element()
}

fn note(shell: &Shell, text: impl Into<String>) -> AnyElement {
    let theme = shell.theme.clone();
    div()
        .text_size(px(theme.type_scale.small))
        .text_color(theme.colors.text_muted)
        .child(text.into())
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
pub(crate) fn settings_dialog(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let dialog = Dialog::new("settings", SettingsScreen::identity().title)
        .description("Satu tema: Hutan Malam. Tersimpan di settings.yaml folder data.")
        .width(680.0)
        .child(section_chips(shell, entity));
    let mut body = div().flex().flex_col().gap(px(theme.spacing.lg));
    let s = &shell.settings;
    match shell.settings_model.section {
        "jaringan" => {
            body = body
                .child(labeled(
                    shell,
                    entity,
                    "Timeout (detik)",
                    FocusField::SetTimeout,
                    shell.set_timeout.clone(),
                    "30",
                ))
                .child(switch_row(
                    entity,
                    "set-redirect",
                    "Ikuti redirect",
                    s.follow_redirects,
                    |shell| shell.settings.follow_redirects = !shell.settings.follow_redirects,
                ))
                .child(switch_row(
                    entity,
                    "set-tls",
                    "Verifikasi sertifikat TLS",
                    s.verify_tls,
                    |shell| shell.settings.verify_tls = !shell.settings.verify_tls,
                ))
                .child(switch_row(
                    entity,
                    "set-cookies",
                    "Aktifkan cookie jar",
                    s.cookies_enabled,
                    |shell| shell.settings.cookies_enabled = !shell.settings.cookies_enabled,
                ))
                .child(note(shell, "Mode proxy:"))
                .child(proxy_mode_chips(shell, entity))
                .child(labeled(
                    shell,
                    entity,
                    "URL proxy",
                    FocusField::SetProxyUrl,
                    shell.set_proxy_url.clone(),
                    "http://127.0.0.1:8080 / socks5://…",
                ))
                .child(labeled(
                    shell,
                    entity,
                    "Bypass proxy",
                    FocusField::SetProxyBypass,
                    shell.set_proxy_bypass.clone(),
                    "localhost,*.internal",
                ))
                .child(labeled(
                    shell,
                    entity,
                    "Sumber PAC",
                    FocusField::SetProxyPac,
                    shell.set_proxy_pac.clone(),
                    "path file .pac / URL http",
                ))
                .child(labeled(
                    shell,
                    entity,
                    "CA kustom (PEM)",
                    FocusField::SetCaPath,
                    shell.set_ca_path.clone(),
                    "/path/ca.pem",
                ))
                .child(note(
                    shell,
                    format!("Sertifikat klien mTLS: {} entri", s.client_certs.len()),
                ))
                .child(cert_rows(shell, entity))
                .child(labeled(
                    shell,
                    entity,
                    "Cert: host",
                    FocusField::SetCertHost,
                    shell.set_cert_host.clone(),
                    "api.contoh.com / *.contoh.com",
                ))
                .child(labeled(
                    shell,
                    entity,
                    "Cert: path PEM/P12",
                    FocusField::SetCertPath,
                    shell.set_cert_path.clone(),
                    "/path/client.pem",
                ))
                .child(labeled(
                    shell,
                    entity,
                    "Cert: passphrase",
                    FocusField::SetCertPass,
                    shell.set_cert_pass.clone(),
                    "(opsional)",
                ))
                .child(
                    div().flex().flex_row().child(
                        Button::new("cert-add", "+ Tambah sertifikat")
                            .variant(ButtonVariant::Secondary)
                            .on_click(click(entity, |shell, cx| {
                                let host = shell.set_cert_host.value().trim().to_string();
                                let path = shell.set_cert_path.value().trim().to_string();
                                if host.is_empty() || path.is_empty() {
                                    shell.status =
                                        "Host dan path sertifikat wajib diisi".to_string();
                                } else {
                                    shell.settings.client_certs.push(ClientCert {
                                        host,
                                        cert_path: path,
                                        passphrase: shell.set_cert_pass.value().to_string(),
                                    });
                                    shell.set_cert_host.set_value(String::new());
                                    shell.set_cert_path.set_value(String::new());
                                    shell.set_cert_pass.set_value(String::new());
                                    shell.persist_settings();
                                    shell.status = "Sertifikat klien ditambah".to_string();
                                }
                                cx.notify();
                            })),
                    ),
                );
        }
        "script" => {
            body = body
                .child(note(shell, "Mode sandbox script:"))
                .child(script_mode_chips(shell, entity))
                .child(labeled(
                    shell,
                    entity,
                    "Timeout script (detik)",
                    FocusField::SetScriptTimeout,
                    shell.set_script_timeout.clone(),
                    "10",
                ))
                .child(note(
                    shell,
                    "Keybindings — satu baris `slug = chord`, chord kosong mematikan. \
                     Contoh: command_palette = ctrl+k",
                ))
                .child(div().flex().flex_col().h(px(180.0)).child(multiline_field(
                    shell,
                    entity,
                    "set-keybindings",
                    shell.set_keybindings.clone(),
                    FocusField::SetKeybindings,
                    "send_request = ctrl+enter",
                )))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(theme.spacing.md))
                        .child(
                            Button::new("kb-apply", "Terapkan keybindings")
                                .variant(ButtonVariant::Primary)
                                .on_click(click(entity, |shell, cx| {
                                    shell.apply_keybindings_text(cx);
                                })),
                        )
                        .child(
                            Button::new("kb-reset", "Reset ke bawaan")
                                .variant(ButtonVariant::Ghost)
                                .on_click(click(entity, |shell, cx| {
                                    shell.settings.keybindings.clear();
                                    shell.persist_settings();
                                    shell.sync_settings_inputs();
                                    shell.status = "Keybindings direset".to_string();
                                    cx.notify();
                                })),
                        ),
                );
        }
        "cache" => {
            let root = shell.root_storage.root().clone();
            let ws = shell.storage.root().clone();
            let size_tenths_mb = super::actions::dir_size(&root) / 104_858;
            body = body
                .child(note(
                    shell,
                    format!(
                        "Folder data: {} ({}.{} MB) · Workspace aktif: {}",
                        root.display(),
                        size_tenths_mb / 10,
                        size_tenths_mb % 10,
                        ws.display()
                    ),
                ))
                .child(note(
                    shell,
                    format!(
                        "Riwayat: {} entri · Cookie: {} · Koleksi: {}",
                        shell.history.len(),
                        shell.cookies.cookies.len(),
                        shell.store.collections.collections().len()
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(theme.spacing.md))
                        .child(
                            Button::new("cache-history", "Bersihkan riwayat")
                                .variant(ButtonVariant::Secondary)
                                .on_click(click(entity, |shell, cx| {
                                    shell.overlay = Overlay::Confirm(ConfirmKind::ClearHistory);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("cache-cookies", "Bersihkan cookie")
                                .variant(ButtonVariant::Secondary)
                                .on_click(click(entity, |shell, cx| {
                                    shell.overlay = Overlay::Confirm(ConfirmKind::ClearCookies);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("cache-open", "Buka folder data")
                                .variant(ButtonVariant::Ghost)
                                .on_click(click(entity, |shell, cx| {
                                    shell.execute_app_action(
                                        domain::actions::AppAction::OpenDataFolder,
                                        cx,
                                    );
                                })),
                        ),
                );
        }
        "tentang" => {
            body = body
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(theme.spacing.md))
                        .items_center()
                        .child(Badge::new("about-ver", "Nyawit API 2.0.0-alpha.1").tone(Tone::Accent))
                        .child(Badge::new("about-theme", "Tema Hutan Malam").tone(Tone::Neutral)),
                )
                .child(note(
                    shell,
                    "Penguji API local-first: koleksi YAML, environment, script bru.*, \
                     runner, cookie jar. Format: *.nyawit.yaml / *.nyawit-env.yaml.",
                ))
                .child(note(
                    shell,
                    format!(
                        "Workspace aktif: {} · Folder data: {} · Folder workspace: {}",
                        shell.store.workspace.active_name(),
                        shell.root_storage.root().display(),
                        shell.storage.root().display()
                    ),
                ))
                .child(note(
                    shell,
                    "Shortcut: Ctrl+K palette · Ctrl+T tab · Ctrl+W tutup · Ctrl+S simpan · \
                     Ctrl+Enter kirim · Ctrl+B sidebar · Ctrl+F cari · Ctrl+C/V/X/Z clipboard/undo.",
                ));
        }
        _ => {
            body = body
                .child(switch_row(
                    entity,
                    "set-autosave",
                    "Auto-save tab kotor",
                    s.auto_save,
                    |shell| shell.settings.auto_save = !shell.settings.auto_save,
                ))
                .child(labeled(
                    shell,
                    entity,
                    "Jeda auto-save (detik)",
                    FocusField::SetAutoSaveDelay,
                    shell.set_auto_save_delay.clone(),
                    "30",
                ))
                .child(switch_row(
                    entity,
                    "set-notif",
                    "Notifikasi",
                    s.notifications_enabled,
                    |shell| {
                        shell.settings.notifications_enabled =
                            !shell.settings.notifications_enabled;
                    },
                ))
                .child(switch_row(
                    entity,
                    "set-updates",
                    "Cek pembaruan saat dibuka",
                    s.check_updates_on_start,
                    |shell| {
                        shell.settings.check_updates_on_start =
                            !shell.settings.check_updates_on_start;
                    },
                ))
                .child(labeled(
                    shell,
                    entity,
                    "Ukuran font UI",
                    FocusField::SetFontSize,
                    shell.set_font_size.clone(),
                    "14",
                ))
                .child(labeled(
                    shell,
                    entity,
                    "Zoom UI (%)",
                    FocusField::SetZoom,
                    shell.set_zoom.clone(),
                    "100",
                ))
                .child(note(
                    shell,
                    "Font (10–24) dan zoom (50–200%) menskala tema secara live dan \
                     tersimpan di settings.",
                ));
        }
    }
    dialog
        .child(
            div()
                .id("settings-scroll")
                .h(px((shell.window_height - 260.0).clamp(240.0, 560.0)))
                .overflow_y_scroll()
                .child(body),
        )
        .action(
            Button::new("settings-close", "Tutup")
                .variant(ButtonVariant::Primary)
                .on_click(click(entity, |shell, cx| {
                    shell.navigator.pop();
                    shell.overlay = Overlay::None;
                    cx.notify();
                })),
        )
        .on_backdrop(click(entity, |shell, cx| {
            shell.navigator.pop();
            shell.overlay = Overlay::None;
            cx.notify();
        }))
        .into_any_element()
}

fn proxy_mode_chips(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(theme.spacing.sm));
    for (mode, label) in [
        (ProxyMode::Off, "Mati"),
        (ProxyMode::Manual, "Manual"),
        (ProxyMode::System, "Sistem"),
        (ProxyMode::Pac, "PAC"),
    ] {
        row = row.child(
            Chip::new(format!("proxy-{}", mode.label()), label)
                .selected(shell.settings.proxy_mode == mode)
                .on_click(click(entity, move |shell, cx| {
                    shell.settings.proxy_mode = mode;
                    shell.persist_settings();
                    cx.notify();
                })),
        );
    }
    row.into_any_element()
}

fn script_mode_chips(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(theme.spacing.sm));
    for (mode, label) in [
        (ScriptMode::Safe, "Safe (sandbox)"),
        (ScriptMode::Developer, "Developer"),
    ] {
        row = row.child(
            Chip::new(format!("script-mode-{label}"), label)
                .selected(shell.settings.script_mode == mode)
                .on_click(click(entity, move |shell, cx| {
                    shell.settings.script_mode = mode;
                    shell.persist_settings();
                    cx.notify();
                })),
        );
    }
    row.into_any_element()
}

fn cert_rows(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div().flex().flex_col().gap(px(theme.spacing.xs));
    for (index, cert) in shell.settings.client_certs.iter().enumerate() {
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme.type_scale.small))
                        .text_color(theme.colors.text_secondary)
                        .child(format!("{} → {}", cert.host, cert.cert_path)),
                )
                .child(
                    IconButton::new(format!("cert-del-{index}"), "×")
                        .tooltip("Hapus sertifikat")
                        .danger(true)
                        .on_click(click(entity, move |shell, cx| {
                            if index < shell.settings.client_certs.len() {
                                shell.settings.client_certs.remove(index);
                                shell.persist_settings();
                                shell.status = "Sertifikat dihapus".to_string();
                            }
                            cx.notify();
                        })),
                ),
        );
    }
    column.into_any_element()
}
