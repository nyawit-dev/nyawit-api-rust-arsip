# Peta UI Nyawit API

Peta konseptual UI desktop: halaman, pemilik state, perpindahan, pemecahan.
Basis: v1.1.0 (`4e25a14`). Acuan: Compose Multiplatform + Voyager diterapkan
pada GPUI. Sebelum menambah halaman, cari di registry §5; belum ada barisnya
berarti belum diputuskan.

## 1. Ringkasan

Sekarang: satu pohon render, tiga percabangan terkait — `sidebar_section`
menentukan drawer + (kadang) area utama, `active_tab` menentukan dokumen,
flag boolean menentukan overlay. Target: satu route area utama, satu panel
route drawer, satu workbench dokumen, satu tumpukan overlay.

| Sekarang | Target |
|---|---|
| `sidebar_section` + if/else di `render()` | `Route` + registry |
| `active_tab` + `Tab` | `WorkbenchState` (dokumen) |
| 9 field `*_open: bool` | `Vec<Overlay>` |
| state di `Shell` (±80 field) | state per screen + bersama |

## 2. Fakta sekarang

Shell persisten: rail (12 ikon + Settings), drawer, tab bar, status bar,
dock terminal. Jendela 1280×820, minimum 880×540, compact <1280, drawer
ciut <1100, drawer 220–420 (maks 38% viewport), response maks 60% viewport.

`SidebarSection` bukan daftar halaman: 6 mode berhalaman penuh
(Home/Mock/Git/Specs/AI/Devtools), 6 hanya mengganti drawer
(All/Collections/Runner/Environments/Cookies/History). Gate beta mati →
diam-diam jatuh ke workbench. Tab bar inert di halaman non-workbench.
Drawer hilang saat ciut. "Buka request" menimpa tab aktif.

Workbench: tab = dokumen (HTTP/GraphQL editor+response; WS/gRPC view
khusus), sub-tab request 10, response 5. Settings: sheet overlay 9 seksi.
Overlay melayang 8 + dock terminal bukan overlay. Shortcut lengkap kecuali
navigasi halaman.

## 3. Diagnosis

1. Satu variabel dua makna. 2. If/else di titik render. 3. State menumpuk
di Shell. 4. Overlay flag bukan tumpukan. 5. Tanpa identitas halaman
(back/deep-link mustahil). 6. Dokumen tanpa identitas stabil.

## 4. Model target

Lapisan: Tokens&Theme → Components → Screens → Navigation → Shell;
dependensi hanya ke bawah. Kategori: **Page** (route, back, deep-link),
**Workbench** (dokumen tab), **Panel** (drawer, bukan halaman),
**Overlay** (tumpukan sendiri, Esc tutup teratas).

```
UiState { surface: Page(route)|Workbench, panel: PanelRoute,
          workbench: WorkbenchState, overlays: Vec<Overlay> }
```

Invarian: satu Surface aktif; overlay teratas terima Esc; workbench tetap
hidup saat Page aktif; satu sumber kebenaran halaman aktif.

## 5. Registry

Pages: `home`, `git`, `specs`, `ai` (gate beta_ai_assistant), `devtools`,
`mock` (gate beta_mock_server). Gate mati = halaman "fitur nonaktif".
Workbench: `request/{tab}` identitas stabil; sub-tab bukan route.
Settings nested: `settings/{general,display,keybindings,proxy,certs,ai,
beta,cache,about}`, kedalaman maks 2.
Panels: `panel/all|collections|runner|environments|cookies|history|context`.
Mode→(surface,panel) satu tabel, bukan if/else.
Overlays: palette, onboarding, about, changelog, settings, notifications,
env-menu, style-menu, confirm; import-error banner inline.

## 6. Kontrak screen

Identitas (route/judul/ikon/shortcut/gate), model state, intent, render
murni, lifecycle. Screen tidak menyentuh internal screen lain.

## 7. Kepemilikan state

Hilang saat pindah halaman → milik halaman. Bertahan antar halaman →
state bersama. Bertahan antar sesi → domain/persistensi. Settings global:
tema/font/zoom/splitter/keybinding/env aktif. Domain: workspace, koleksi.
Baru dipersist: surface, panel, seksi settings terakhir, tab.

## 8. Alur data

Intent → update state satu pintu → notify → render murni. Render tanpa
I/O; efektor di luar, hasil kembali sebagai event. Aksi lintas halaman =
intent navigasi.

## 9. Navigasi

Back = pop Page (kosong → home). Esc = tutup overlay teratas. Alt+←/→
back/forward. Settings nested. Workbench di luar stack. Z-order overlay:
menu → sheet → dialog → palette; Esc urutan terbalik, satu sumber.

## 10. Responsif

≥1280 penuh; 1100–1279 compact; 880–1099 rail saja, panel via overlay
sementara (D2); <880 tidak diizinkan.

## 11. Restore & deep link

Sudah: tab, tab aktif/tertutup, koleksi terakhir, runner config, settings.
Belum: halaman, panel, seksi settings. Usulan:
`nyawit://workspace/{ws}/page/{route}`,
`nyawit://workspace/{ws}/collection/{c}/request/{r}`,
`nyawit://settings/{section}`. Prasyarat identitas request stabil.

## 12. Migrasi bertahap

1. Klasifikasi Page/Workbench/Panel/Overlay. 2. Registry route sebagai
data. 3. Pindah halaman termudah ke kontrak screen. 4. Settings nested
stack. 5. WorkbenchState + identitas dokumen. 6. Overlay tumpukan.
7. Restore + deep link. Jangan mulai dari navigator.

## 13. Padanan Voyager (diterapkan v1.2.0)

| Voyager | Rust/GPUI di sini |
|---|---|
| `class XScreen : Screen` | struct + `impl Screen` (`app/src/screen.rs`): Home/Mock/Git/Specs/AI/Devtools + `SettingsScreen` per seksi |
| `ScreenModel` | associated type `Model` = state per layar (`AiState`, `SpecState`, `DevtoolsState`, `WorkspaceState`, `SettingsUiState`, `ServiceState`, `PanelViews`) |
| intent | associated type `Intent`; contoh nyata `AiIntent` + `Shell::dispatch_ai` satu pintu |
| `Navigator` | `Navigator<SidebarSection>` stack push/pop/replace di `NavState`; Alt+Kiri pop; registry `MODE_TABLE` + `page_screen(route)` |
| `TabNavigator` | `TabNavigator<Tab>` di `WorkbenchState` (select/next/previous) |
| nested Navigator | `Navigator<PrefSection>` di Settings (tahap 6) |
| dialog host | `OverlayHost<Overlay>` tumpukan, Esc tutup teratas (tahap 4) |
| lifecycle | `on_enter/on_exit/on_dispose` dipanggil `navigate()`/`go_back()` |
| komponen class | struct builder di `pkg/ui/src/component.rs` (`Button`, `NavRailItem`, `Chip`, `SectionTitle`, `EmptyState`) di atas trait `Component`; komponen khas feature tetap di feature-nya |
| `Content()` | `Screen::render(&self, shell, cx)` |
| rekombinasi | `cx.notify()` GPUI |

## 14. Keputusan (diambil 2026-12-14)

- D1 Koleksi/Runner/Environments/Cookies/History tetap **panel**.
- D2 Drawer ciut: panel jadi **overlay sementara**.
- D3 Gate beta mati: **halaman "fitur nonaktif"**.
- D4 Tab bar **disembunyikan** di halaman non-workbench.
- D5 Buka request: **tab baru + fokus**, idempoten per identitas.
- D6 Sub-tab dokumen **tidak** dipulihkan.
- D7 Shortcut halaman **`Ctrl+Shift+1..9`**.

## 15. Risiko

R1 drawer hilang <1100; R2 tab bar inert; R3 gate beta diam; R4 onboarding
tak bisa Esc; R5 flag overlay bersamaan; R6 Shell ±80 field; R7 request
tanpa identitas.

## 16. Definisi selesai

Tambah halaman = satu baris registry + satu modul screen; surface tidak
menentukan drawer implisit; overlay satu tumpukan; back/Esc/restore
konsisten; kepemilikan state jelas; tak ada field UI baru di Shell tanpa
alasan tercatat di dokumen ini.
