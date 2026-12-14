//! Aksi aplikasi + keybinding kustom + command palette.
//!
//! Satu enum `AppAction` dipakai shortcut keyboard (chord
//! tersimpan di settings.yaml, bisa diubah pengguna) dan
//! command palette Ctrl+K (pencarian fuzzy murni di sini,
//! eksekusi di shell). Model murni tanpa GPUI.

use serde::{Deserialize, Serialize};

/// Semua aksi yang bisa dipicu shortcut/palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppAction {
    SendRequest,
    SaveRequest,
    SaveAll,
    NewTab,
    NewRequest,
    CloseTab,
    CloseOtherTabs,
    ReopenClosedTab,
    NextTab,
    PreviousTab,
    GoToTab(u8),
    CommandPalette,
    SidebarSearch,
    Import,
    CycleEnvironment,
    Environments,
    Collections,
    Runner,
    MockServer,
    Cookies,
    History,
    Preferences,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Prettify,
    Terminal,
    Changelog,
    Notifications,
    CheckUpdates,
    ExportDocs,
    ExportZip,
    ExportOpenCollection,
    WorkspaceHome,
    GitStudio,
    ApiSpecs,
    AiAssistant,
    Devtools,
    ToggleSidebar,
    OpenDataFolder,
    OpenExportsFolder,
    About,
    Quit,
}

impl AppAction {
    /// Nama stabil untuk settings.yaml / file keybinding.
    pub fn slug(self) -> String {
        match self {
            AppAction::GoToTab(index) => format!("go_to_tab_{index}"),
            other => format!("{other:?}")
                .chars()
                .enumerate()
                .flat_map(|(index, ch)| {
                    if ch.is_ascii_uppercase() && index > 0 {
                        vec!['_', ch.to_ascii_lowercase()]
                    } else {
                        vec![ch.to_ascii_lowercase()]
                    }
                })
                .collect(),
        }
    }

    pub fn from_slug(slug: &str) -> Option<AppAction> {
        let slug = slug.trim().to_ascii_lowercase().replace('-', "_");
        if let Some(rest) = slug.strip_prefix("go_to_tab_") {
            return rest.parse::<u8>().ok().map(AppAction::GoToTab);
        }
        AppAction::all()
            .into_iter()
            .find(|action| action.slug() == slug)
    }

    pub fn label(self) -> String {
        match self {
            AppAction::SendRequest => "Kirim request".to_string(),
            AppAction::SaveRequest => "Simpan request".to_string(),
            AppAction::SaveAll => "Simpan semua tab".to_string(),
            AppAction::NewTab => "Tab baru".to_string(),
            AppAction::NewRequest => "Request baru".to_string(),
            AppAction::CloseTab => "Tutup tab".to_string(),
            AppAction::CloseOtherTabs => "Tutup tab lain".to_string(),
            AppAction::ReopenClosedTab => "Buka lagi tab tertutup".to_string(),
            AppAction::NextTab => "Tab berikutnya".to_string(),
            AppAction::PreviousTab => "Tab sebelumnya".to_string(),
            AppAction::GoToTab(index) => format!("Ke tab {index}"),
            AppAction::CommandPalette => "Command palette".to_string(),
            AppAction::SidebarSearch => "Cari di sidebar".to_string(),
            AppAction::Import => "Import collection".to_string(),
            AppAction::CycleEnvironment => "Ganti environment aktif".to_string(),
            AppAction::Environments => "Buka environments".to_string(),
            AppAction::Collections => "Buka collections".to_string(),
            AppAction::Runner => "Buka runner".to_string(),
            AppAction::MockServer => "Buka mock server".to_string(),
            AppAction::Cookies => "Buka cookies".to_string(),
            AppAction::History => "Buka riwayat".to_string(),
            AppAction::Preferences => "Buka preferences".to_string(),
            AppAction::ZoomIn => "Perbesar tampilan".to_string(),
            AppAction::ZoomOut => "Perkecil tampilan".to_string(),
            AppAction::ZoomReset => "Zoom normal".to_string(),
            AppAction::Prettify => "Prettify body".to_string(),
            AppAction::Terminal => "Terminal terintegrasi".to_string(),
            AppAction::Changelog => "Lihat changelog".to_string(),
            AppAction::Notifications => "Notifikasi".to_string(),
            AppAction::CheckUpdates => "Cek pembaruan".to_string(),
            AppAction::ExportDocs => "Export dokumentasi HTML".to_string(),
            AppAction::ExportZip => "Export collection ZIP".to_string(),
            AppAction::ExportOpenCollection => "Export OpenCollection".to_string(),
            AppAction::WorkspaceHome => "Buka home workspace".to_string(),
            AppAction::GitStudio => "Buka Git Studio".to_string(),
            AppAction::ApiSpecs => "Buka API specs".to_string(),
            AppAction::AiAssistant => "Buka asisten AI".to_string(),
            AppAction::Devtools => "Buka devtools (log + performa)".to_string(),
            AppAction::ToggleSidebar => "Ciutkan/tampilkan sidebar".to_string(),
            AppAction::OpenDataFolder => "Buka folder data workspace".to_string(),
            AppAction::OpenExportsFolder => "Buka folder exports".to_string(),
            AppAction::About => "Tentang / dukungan (Golden)".to_string(),
            AppAction::Quit => "Keluar".to_string(),
        }
    }

    pub fn all() -> Vec<AppAction> {
        let mut actions = vec![
            AppAction::SendRequest,
            AppAction::SaveRequest,
            AppAction::SaveAll,
            AppAction::NewTab,
            AppAction::NewRequest,
            AppAction::CloseTab,
            AppAction::CloseOtherTabs,
            AppAction::ReopenClosedTab,
            AppAction::NextTab,
            AppAction::PreviousTab,
            AppAction::CommandPalette,
            AppAction::SidebarSearch,
            AppAction::Import,
            AppAction::CycleEnvironment,
            AppAction::Environments,
            AppAction::Collections,
            AppAction::Runner,
            AppAction::MockServer,
            AppAction::Cookies,
            AppAction::History,
            AppAction::Preferences,
            AppAction::ZoomIn,
            AppAction::ZoomOut,
            AppAction::ZoomReset,
            AppAction::Prettify,
            AppAction::Terminal,
            AppAction::Changelog,
            AppAction::Notifications,
            AppAction::CheckUpdates,
            AppAction::ExportDocs,
            AppAction::ExportZip,
            AppAction::ExportOpenCollection,
            AppAction::WorkspaceHome,
            AppAction::GitStudio,
            AppAction::ApiSpecs,
            AppAction::AiAssistant,
            AppAction::Devtools,
            AppAction::ToggleSidebar,
            AppAction::OpenDataFolder,
            AppAction::OpenExportsFolder,
            AppAction::About,
            AppAction::Quit,
        ];
        for index in 1..=9 {
            actions.push(AppAction::GoToTab(index));
        }
        actions
    }
}

/// Satu ikatan chord -> aksi (tersimpan di settings.yaml).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBinding {
    pub action: AppAction,
    /// Chord ternormalisasi, mis. `ctrl+shift+w`.
    pub chord: String,
}

/// Normalisasi chord: modifier urut ctrl/alt/shift/meta lalu
/// tombol, semua huruf kecil. `Ctrl+Shift+W` -> `ctrl+shift+w`,
/// `cmd+k`/`super+k` -> `meta+k`. `None` bila tidak valid.
pub fn normalize_chord(text: &str) -> Option<String> {
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut meta = false;
    let mut key: Option<String> = None;
    for part in text.split('+') {
        let part = part.trim().to_ascii_lowercase();
        match part.as_str() {
            "" => return None,
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "meta" | "cmd" | "command" | "super" | "win" => meta = true,
            "enter" | "return" => key = Some("enter".to_string()),
            "esc" => key = Some("escape".to_string()),
            "space" => key = Some("space".to_string()),
            other => {
                if key.is_some() {
                    return None;
                }
                key = Some(other.to_string());
            }
        }
    }
    let key = key?;
    let mut parts: Vec<&str> = Vec::new();
    if ctrl {
        parts.push("ctrl");
    }
    if alt {
        parts.push("alt");
    }
    if shift {
        parts.push("shift");
    }
    if meta {
        parts.push("meta");
    }
    let mut chord = parts.join("+");
    if !chord.is_empty() {
        chord.push('+');
    }
    chord.push_str(&key);
    Some(chord)
}

/// Chord dari event keyboard mentah (modifier + nama tombol
/// GPUI). Platform (Cmd di macOS) diperlakukan sebagai ctrl
/// agar shortcut sama di semua OS.
#[allow(clippy::fn_params_excessive_bools)] // modifier keyboard
pub fn chord_from_parts(
    control: bool,
    platform: bool,
    alt: bool,
    shift: bool,
    key: &str,
) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if control || platform {
        parts.push("ctrl");
    }
    if alt {
        parts.push("alt");
    }
    if shift {
        parts.push("shift");
    }
    let key = key.trim().to_ascii_lowercase();
    if key.is_empty()
        || matches!(
            key.as_str(),
            "control" | "alt" | "shift" | "platform" | "meta" | "super" | "command"
        )
    {
        return None;
    }
    // Shift+digit menghasilkan simbol di sebagian layout; tombol
    // GPUI tetap nama digitnya, jadi chord ctrl+1 stabil.
    parts.push(&key);
    Some(parts.join("+"))
}

/// Shortcut bawaan (set lengkap batch 6).
pub fn default_keybindings() -> Vec<KeyBinding> {
    let pairs: &[(AppAction, &str)] = &[
        (AppAction::SendRequest, "ctrl+enter"),
        (AppAction::SaveRequest, "ctrl+s"),
        (AppAction::SaveAll, "ctrl+shift+s"),
        (AppAction::NewTab, "ctrl+t"),
        (AppAction::NewRequest, "ctrl+n"),
        (AppAction::CloseTab, "ctrl+w"),
        (AppAction::CloseOtherTabs, "ctrl+shift+w"),
        (AppAction::ReopenClosedTab, "ctrl+shift+t"),
        (AppAction::NextTab, "ctrl+tab"),
        (AppAction::PreviousTab, "ctrl+shift+tab"),
        (AppAction::CommandPalette, "ctrl+k"),
        (AppAction::ToggleSidebar, "ctrl+b"),
        (AppAction::SidebarSearch, "ctrl+f"),
        (AppAction::Import, "ctrl+o"),
        (AppAction::CycleEnvironment, "ctrl+e"),
        (AppAction::Preferences, "ctrl+,"),
        (AppAction::ZoomIn, "ctrl+="),
        (AppAction::ZoomOut, "ctrl+-"),
        (AppAction::ZoomReset, "ctrl+0"),
        (AppAction::Prettify, "alt+shift+f"),
        (AppAction::Terminal, "ctrl+`"),
        (AppAction::Quit, "ctrl+q"),
    ];
    let mut bindings: Vec<KeyBinding> = pairs
        .iter()
        .map(|(action, chord)| KeyBinding {
            action: *action,
            chord: (*chord).to_string(),
        })
        .collect();
    for index in 1..=9u8 {
        bindings.push(KeyBinding {
            action: AppAction::GoToTab(index),
            chord: format!("ctrl+{index}"),
        });
    }
    bindings
}

/// Gabungkan bawaan + kustom pengguna (kustom menang per aksi;
/// chord kosong = shortcut dimatikan).
pub fn effective_keybindings(custom: &[KeyBinding]) -> Vec<KeyBinding> {
    let mut bindings = default_keybindings();
    for entry in custom {
        bindings.retain(|binding| binding.action != entry.action);
        if let Some(chord) = normalize_chord(&entry.chord) {
            bindings.push(KeyBinding {
                action: entry.action,
                chord,
            });
        }
    }
    bindings
}

/// Aksi untuk chord pada daftar efektif.
pub fn action_for_chord(bindings: &[KeyBinding], chord: &str) -> Option<AppAction> {
    let chord = normalize_chord(chord)?;
    bindings
        .iter()
        .find(|binding| binding.chord == chord)
        .map(|binding| binding.action)
}

/// Chord yang dipakai lebih dari satu aksi (untuk peringatan UI).
pub fn keybinding_conflicts(bindings: &[KeyBinding]) -> Vec<String> {
    let mut conflicts = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        if bindings[..index]
            .iter()
            .any(|other| other.chord == binding.chord)
            && !conflicts.contains(&binding.chord)
        {
            conflicts.push(binding.chord.clone());
        }
    }
    conflicts
}

/// Parse teks keybinding per baris `slug = chord` (editor
/// preferences). Baris `#` komentar; chord kosong mematikan.
pub fn parse_keybindings_text(text: &str) -> Result<Vec<KeyBinding>, String> {
    let mut bindings = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (slug, chord) = line
            .split_once('=')
            .ok_or_else(|| format!("baris {}: format slug = chord", index + 1))?;
        let action = AppAction::from_slug(slug)
            .ok_or_else(|| format!("baris {}: aksi tidak dikenal: {}", index + 1, slug.trim()))?;
        let chord = chord.trim();
        if chord.is_empty() {
            bindings.push(KeyBinding {
                action,
                chord: String::new(),
            });
            continue;
        }
        let chord = normalize_chord(chord)
            .ok_or_else(|| format!("baris {}: chord tidak valid: {chord}", index + 1))?;
        bindings.push(KeyBinding { action, chord });
    }
    Ok(bindings)
}

/// Teks editor keybinding dari daftar efektif.
pub fn keybindings_to_text(bindings: &[KeyBinding]) -> String {
    bindings
        .iter()
        .map(|binding| format!("{} = {}", binding.action.slug(), binding.chord))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------
// Command palette
// ---------------------------------------------------------------------

/// Tujuan eksekusi item palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteAction {
    App(AppAction),
    OpenRequest { collection: String, request: String },
    OpenCollection(String),
    OpenSettingsSection(String),
    ActivateEnvironment(String),
}

/// Satu item command palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    pub title: String,
    pub subtitle: String,
    pub category: String,
    pub action: PaletteAction,
}

impl PaletteItem {
    pub fn new(
        title: impl Into<String>,
        subtitle: impl Into<String>,
        category: impl Into<String>,
        action: PaletteAction,
    ) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            category: category.into(),
            action,
        }
    }
}

/// Skor fuzzy subsequence: semua karakter query harus muncul
/// berurutan; awal kata + kedekatan memberi bonus. `None` =
/// tidak cocok.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    let query: Vec<char> = query.trim().to_ascii_lowercase().chars().collect();
    if query.is_empty() {
        return Some(0);
    }
    let candidate_chars: Vec<char> = candidate.to_ascii_lowercase().chars().collect();
    let mut score: i32 = 0;
    let mut position = 0usize;
    let mut previous_match: Option<usize> = None;
    for wanted in &query {
        let mut found = None;
        while position < candidate_chars.len() {
            if candidate_chars[position] == *wanted {
                found = Some(position);
                position += 1;
                break;
            }
            position += 1;
        }
        let index = found?;
        score += 10;
        if index == 0
            || candidate_chars
                .get(index.wrapping_sub(1))
                .is_some_and(|ch| !ch.is_alphanumeric())
        {
            score += 15;
        }
        if previous_match == Some(index.wrapping_sub(1)) {
            score += 8;
        }
        previous_match = Some(index);
    }
    // Kandidat lebih pendek lebih relevan.
    #[allow(clippy::cast_possible_wrap)]
    let penalty = (candidate_chars.len() as i32).min(60);
    Some(score - penalty / 4)
}

/// Cari item palette: cocokkan judul + subjudul + kategori,
/// urut skor tertinggi, maks `limit`.
pub fn search_palette(items: &[PaletteItem], query: &str, limit: usize) -> Vec<PaletteItem> {
    // Skor dulu tanpa clone: hanya `limit` item teratas yang di-clone,
    // jadi palette berisi ribuan request tetap murah per ketikan.
    let mut scored: Vec<(i32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let haystack = format!("{} {} {}", item.title, item.subtitle, item.category);
            fuzzy_score(query, &haystack).map(|score| (score, index))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, index)| items[index].clone())
        .collect()
}

/// Bandingkan versi semver sederhana (`v0.11.0` > `0.10.0`).
/// Mengembalikan true bila `candidate` lebih baru dari `current`.
pub fn version_is_newer(candidate: &str, current: &str) -> bool {
    fn parts(version: &str) -> Vec<u64> {
        version
            .trim()
            .trim_start_matches('v')
            .split(['.', '-'])
            .map(|part| {
                part.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    }
    let candidate = parts(candidate);
    let current = parts(current);
    for index in 0..candidate.len().max(current.len()) {
        let a = candidate.get(index).copied().unwrap_or(0);
        let b = current.get(index).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_normalisasi_dan_parse() {
        assert_eq!(
            normalize_chord("Ctrl+Shift+W").as_deref(),
            Some("ctrl+shift+w")
        );
        assert_eq!(normalize_chord("cmd+k").as_deref(), Some("meta+k"));
        assert_eq!(
            normalize_chord("alt+shift+f").as_deref(),
            Some("alt+shift+f")
        );
        assert_eq!(normalize_chord("ctrl+,").as_deref(), Some("ctrl+,"));
        assert!(normalize_chord("ctrl+").is_none());
        assert!(normalize_chord("a+b").is_none());
        assert_eq!(
            chord_from_parts(true, false, false, true, "W").as_deref(),
            Some("ctrl+shift+w")
        );
        assert_eq!(
            chord_from_parts(false, true, false, false, "k").as_deref(),
            Some("ctrl+k")
        );
    }

    #[test]
    fn keybinding_bawaan_dan_kustom() {
        let defaults = default_keybindings();
        assert_eq!(
            action_for_chord(&defaults, "ctrl+k"),
            Some(AppAction::CommandPalette)
        );
        assert_eq!(
            action_for_chord(&defaults, "ctrl+3"),
            Some(AppAction::GoToTab(3))
        );
        assert_eq!(
            action_for_chord(&defaults, "alt+shift+f"),
            Some(AppAction::Prettify)
        );
        let custom =
            parse_keybindings_text("send_request = ctrl+shift+enter\nquit =\n").expect("parse");
        let effective = effective_keybindings(&custom);
        assert_eq!(
            action_for_chord(&effective, "ctrl+shift+enter"),
            Some(AppAction::SendRequest)
        );
        assert_eq!(action_for_chord(&effective, "ctrl+enter"), None);
        assert_eq!(action_for_chord(&effective, "ctrl+q"), None);
        assert_eq!(keybinding_conflicts(&effective).len(), 0);
        let conflict = effective_keybindings(&[KeyBinding {
            action: AppAction::Quit,
            chord: "ctrl+k".to_string(),
        }]);
        assert_eq!(keybinding_conflicts(&conflict), vec!["ctrl+k".to_string()]);
    }

    #[test]
    fn palette_search_fuzzy() {
        let items = vec![
            PaletteItem::new(
                "Kirim request",
                "ctrl+enter",
                "Aksi",
                PaletteAction::App(AppAction::SendRequest),
            ),
            PaletteItem::new(
                "daftar produk",
                "GET {{baseUrl}}/produk",
                "Toko",
                PaletteAction::OpenRequest {
                    collection: "Toko".to_string(),
                    request: "daftar produk".to_string(),
                },
            ),
            PaletteItem::new(
                "Mock server",
                "dashboard",
                "Aksi",
                PaletteAction::App(AppAction::MockServer),
            ),
        ];
        let found = search_palette(&items, "mock", 10);
        assert_eq!(found[0].title, "Mock server");
        let found = search_palette(&items, "produk", 10);
        assert_eq!(found[0].title, "daftar produk");
        assert_eq!(search_palette(&items, "zzzz", 10).len(), 0);
        assert_eq!(search_palette(&items, "", 2).len(), 2);
    }

    #[test]
    fn palette_search_seribu_item() {
        let items: Vec<PaletteItem> = (0..1000)
            .map(|index| {
                PaletteItem::new(
                    if index == 999 {
                        "request-0999 zebra".to_string()
                    } else {
                        format!("request-{index:04}")
                    },
                    format!("GET http://127.0.0.1/items/{index}"),
                    "Bench",
                    PaletteAction::OpenRequest {
                        collection: "Bench".to_string(),
                        request: format!("request-{index:04}"),
                    },
                )
            })
            .collect();
        let found = search_palette(&items, "zebra", 12);
        assert_eq!(found[0].title, "request-0999 zebra");
        assert!(found.len() <= 12);
    }

    /// Benchmark manual (docs/PERFORMANCE.md):
    /// `cargo test --release -p domain bench_palette -- --ignored --nocapture`
    #[test]
    #[ignore = "benchmark manual, bukan tes kebenaran"]
    fn bench_palette_seribu_item() {
        let items: Vec<PaletteItem> = (0..1000)
            .map(|index| {
                PaletteItem::new(
                    format!("request-{index:04} folder-{}", index / 100),
                    format!("GET http://127.0.0.1/items/{index}"),
                    "Bench",
                    PaletteAction::OpenRequest {
                        collection: "Bench".to_string(),
                        request: format!("request-{index:04}"),
                    },
                )
            })
            .collect();
        let start = std::time::Instant::now();
        let mut total = 0usize;
        for _ in 0..1000 {
            total += search_palette(&items, "request-0999", 12).len();
        }
        println!(
            "search_palette 1000 item x1000: {:?} (total hasil {total})",
            start.elapsed()
        );
    }

    #[test]
    fn versi_lebih_baru() {
        assert!(version_is_newer("v0.11.0", "0.10.0"));
        assert!(!version_is_newer("v0.10.0", "0.10.0"));
        assert!(!version_is_newer("v0.9.9", "0.10.0"));
    }
}
