# Peta UI Nyawit API

> **Penyederhanaan v1.3.0 (ala Bruno):** rail 13 mode dihapus;
> sidebar satu drawer ber-tab Koleksi/Env/Cookie/Riwayat;
> area utama selalu workbench; halaman Home/Git/Specs/AI/
> Devtools/Mock, Runner, terminal, notifikasi, onboarding,
> dan pemilih style di top bar disembunyikan (kode tetap ada,
> tidak ditampilkan; style dipilih di Settings > Display).
> `app/src` dikelompokkan per fungsi: `shell/ navigation/
> screens/ panels/ workbench/ overlays/ settings/ workspace/`
> (tiap folder `mod.rs`); root hanya `main.rs` + `di.rs`.
> Bagian dokumen di bawah yang menyebut rail/halaman adalah
> catatan arsitektur sebelum penyederhanaan.


Peta konseptual UI desktop: halaman, pemilik state, perpindahan, dan cara
memecahnya agar mudah dimanage. Dokumen ini **tidak** mengubah kode.

- Berlaku untuk **v1.2.0** (commit `a62f325`).
- Riwayat: disusun untuk v1.1.0 (`4e25a14`), lalu diperbarui setelah refactor
  tahap 1–6 + Voyager diterapkan.
- Acuan desain: Compose Multiplatform + Voyager (Screen, ScreenModel,
  Navigator, dialog host), diterapkan pada GPUI.

Cara pakai:

1. Sebelum menambah halaman, cari di **§5 Registry**. Belum ada barisnya =
   belum diputuskan; tambahkan baris dulu, baru kodenya.
2. Sebelum menambah state ke `Shell`, cek **§7**. Kalau tidak memenuhi aturan
   di sana, state itu bukan milik shell.
3. Sebelum mengubah perilaku back/Esc/overlay, baca **§8**.

---

## 1. Ringkasan dan status

Model yang dipakai sekarang:

```
mode rail  →  MODE_TABLE  →  (Surface, PanelRoute)
Surface    =  Page(Route) | Workbench
PanelRoute =  isi drawer (panel, bukan halaman)
Workbench  =  TabNavigator<Tab> + identitas dokumen stabil
Overlay    =  OverlayHost<Overlay> (tumpukan, Esc menutup teratas)
Settings   =  Navigator<PrefSection> (nested)
```

| Area | v1.1.0 | v1.2.0 |
|---|---|---|
| Navigasi | `sidebar_section` + if/else | `MODE_TABLE` + `Surface`/`PanelRoute` |
| Halaman | fungsi `render_*` di satu file | trait `Screen` + `PageScreen` |
| State | `Shell` 77 field rata | sub-struct per layar (`NavState`, `AiState`, …) |
| Dokumen | tab tanpa identitas | `WorkbenchState` + `DocumentOrigin` |
| Overlay | 8 flag boolean | `OverlayHost<Overlay>` |
| Settings | overlay datar | `Navigator<PrefSection>` |
| Restore | tab saja | + surface, panel, seksi settings |
| Deep link | belum ada | CLI arg + input palette |

Sisa pekerjaan ada di **§11** (risiko/gap) dan **§12** (rencana lanjutan).
Ini bukan dokumen "selesai total": refactor besar sudah lewat, tetapi beberapa
perilaku navigasi belum konsisten.

---

## 2. Fakta UI sekarang

### 2.1 Kerangka shell

Urutan render (`app/src/shell/root_render.rs`, `impl Render for Shell`):

```
backdrop (style tema aktif)
└── baris: [ rail | drawer | splitter ] + main column
    ├── rail        : 12 mode (MODE_TABLE) + tombol Settings
    ├── drawer      : switcher workspace + isi PanelRoute
    └── main column : header (tab bar ATAU page header) + konten + dock terminal
└── status bar
└── overlay layer (deferred + anchored, tidak menggeser layout)
```

Persisten: rail, drawer, header, status bar, dock terminal.

| Hal | Nilai | Sumber |
|---|---|---|
| Jendela default | 1280 × 820 | `app/src/main.rs` |
| Jendela minimum | 880 × 540 | `WindowOptions` |
| `compact` (padding rapat) | lebar < 1280 | `Shell::compact` |
| Sidebar ciut otomatis | lebar < 1100 | `Shell::sidebar_collapsed` |
| Lebar drawer | 220..420, maks 38% viewport | `Shell::drawer_width` |
| Tinggi panel response | 140..720, maks 60% viewport | `Shell::response_height` |
| Lebar rail | 76 px (64 px saat compact) | `app/src/panels/rail_drawer.rs` |

Dua perilaku penting:

- **Tab bar hanya di workbench.** Di halaman penuh, header diganti
  `render_page_header` (ikon + judul + aksi top bar). Ini keputusan D4;
  tab bar tidak lagi inert.
- **Drawer ciut = panel overlay.** Di lebar < 1100 (atau saat user menciutkan
  sidebar), drawer tidak dirender inline; memilih mode membuka
  `Overlay::Panel` berisi drawer. Ini keputusan D2.

### 2.2 Registry mode rail (`MODE_TABLE`)

`SidebarSection` hanyalah **mode rail**. Isi area utama dan drawer diturunkan
dari tabel, bukan dari if/else. Sumber: `app/src/navigation/route.rs`.

| id | Label | Surface | Panel | Gate | Shortcut |
|---|---|---|---|---|---|
| `all` | Semua | Workbench | `All` | — | `Ctrl+Shift+1` |
| `home` | Home | `Page(Home)` | `Context` | — | `Ctrl+Shift+2` |
| `collections` | Koleksi | Workbench | `Collections` | — | `Ctrl+Shift+3` |
| `runner` | Runner | Workbench | `Runner` | — | `Ctrl+Shift+4` |
| `mock` | Mock | `Page(Mock)` | `Context` | `MockServer` | `Ctrl+Shift+5` |
| `git` | Git | `Page(Git)` | `Context` | — | `Ctrl+Shift+6` |
| `specs` | Specs | `Page(Specs)` | `Context` | — | `Ctrl+Shift+7` |
| `ai` | AI | `Page(Ai)` | `Context` | `AiAssistant` | `Ctrl+Shift+8` |
| `environments` | Env | Workbench | `Environments` | — | `Ctrl+Shift+9` |
| `cookies` | Cookie | Workbench | `Cookies` | — | — |
| `history` | Riwayat | Workbench | `History` | — | — |
| `devtools` | Dev | `Page(Devtools)` | `Context` | — | — |

Gate beta:

- Gate mati → `render_beta_disabled` (halaman "fitur nonaktif" + tombol ke
  Preferences → Beta). Tidak lagi diam-diam jatuh ke editor (D3).
- Gate hanya ada di `mock` dan `ai`.

### 2.3 Panel drawer (`PanelRoute`)

| Panel | Isi |
|---|---|
| `All` | **bertab**: Koleksi, Env, Cookie, Riwayat (sub-tab terakhir disimpan) + editor `.env` |
| `Collections` | pohon koleksi + recent |
| `Runner` | konfigurasi, hasil live, timeline |
| `Environments` | daftar environment + editor `.env` |
| `Cookies` | daftar cookie |
| `History` | riwayat request |
| `Context` | switcher workspace (untuk halaman penuh) |

Panel bukan halaman: tidak masuk stack, tidak bisa di-deep-link, tidak
memiliki back sendiri (D1).

### 2.4 Workbench dokumen

| Bagian | Tipe | Isi |
|---|---|---|
| identitas | `Tab` | `id: String`, `origin: Option<DocumentOrigin>`, `kind` |
| dokumen | entity | `editor`, `response`, `websocket`, `grpc` |
| hasil | `Tab` | `last_response`, `ws_handle`, `sse_stop`, subscriptions |
| navigator | `TabNavigator<Tab>` | `items`, `active`; select/next/previous melingkar |

`DocumentOrigin` = `(workspace, collection, request)` dan di-encode dengan
pemisah `\u{1f}` untuk persistensi (`tab_origins`).

Aturan buka request (`Shell::open_request`, D5):

1. Kalau origin sudah terbuka → fokus tab itu (idempoten).
2. Kalau hanya ada satu tab kosong dan tidak dirty → pakai tab itu.
3. Selain itu → tab baru + fokus.
4. Setelah itu pindah ke mode `Collections` dan simpan sesi.

Sub-tab **bukan** route:

- Request (10): Params, Headers, Auth, Body, Script, Tests, Assertions,
  GraphQl, Docs, Settings.
- Response (5): Body (Pretty/Raw/Preview), Tests, Preview, Examples, Timeline.

Sub-tab adalah state dokumen dan **tidak** dipulihkan (D6).

### 2.5 Settings (nested navigator)

Settings adalah overlay `Overlay::Settings` berisi `Navigator<PrefSection>`:

- Kedalaman 1 = daftar semua seksi.
- `go_section` push seksi (kalau sudah di seksi, `replace`).
- Tombol "← Semua pengaturan" pop ke daftar.
- Seksi terakhir disimpan (`session.settings_section`) dan dipulihkan.

| id | Label |
|---|---|
| `general` | General |
| `display` | Display |
| `keybindings` | Keybindings |
| `proxy` | Proxy |
| `certs` | Certs |
| `ai` | AI |
| `beta` | Beta |
| `cache` | Cache |
| `about` | About/Golden |

### 2.6 Overlay, dock, dan urutan tutup

`OverlayHost<Overlay>` menyimpan tumpukan; urutan tumpukan = urutan z =
urutan Esc (teratas dulu). Identitas overlay (`state.rs`):

| Overlay | Bentuk | Modal | Posisi | Penutup |
|---|---|---|---|---|
| `Panel` | drawer | tidak | kiri, top 16 | scrim / toggle |
| `EnvMenu` | menu | tidak | kanan, top 60 | scrim / pilih |
| `StyleMenu` | menu | tidak | kanan, top 60 | scrim / pilih |
| `Overflow` | menu | tidak | kanan, top 60 | scrim / pilih |
| `Settings` | sheet | tidak | kanan, top 60 | scrim / Esc |
| `Notifications` | sheet | tidak | kanan, top 60 | scrim / Esc |
| `Changelog` | dialog | ya | tengah, top 64 | scrim / Esc |
| `About` | dialog | ya | tengah, top 80 | scrim / Esc |
| `Terminal` | **dock** | — | bawah main column | Esc / toggle |
| `Palette` | dialog | ya | tengah, ~10% tinggi | Esc / pilih / scrim |

Catatan:

- `Panel` hanya dirender bila sidebar sedang ciut.
- `Terminal` ada di stack supaya urutan Esc konsisten, tetapi dirender sebagai
  dock (mengurangi tinggi konten), bukan panel melayang.
- **Onboarding di luar stack** dengan prioritas render tertinggi; sengaja
  tidak bisa ditutup lewat scrim maupun Esc (lihat gap G2).
- `Esc` menutup `host.pop()` lebih dulu; kalau stack kosong, menutup field
  settings yang sedang diedit. Tidak ada lagi urutan manual 8 flag.

### 2.7 Shortcut

| Aksi | Chord | Aksi | Chord |
|---|---|---|---|
| Kirim request | `Ctrl+Enter` | Command palette | `Ctrl+K` |
| Simpan | `Ctrl+S` | Cari sidebar | `Ctrl+F` |
| Simpan semua | `Ctrl+Shift+S` | Import | `Ctrl+O` |
| Tab baru | `Ctrl+T` | Ganti environment | `Ctrl+E` |
| Request baru | `Ctrl+N` | Preferences | `Ctrl+,` |
| Tutup tab | `Ctrl+W` | Zoom in/out/reset | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` |
| Tutup tab lain | `Ctrl+Shift+W` | Prettify | `Alt+Shift+F` |
| Buka tab tertutup | `Ctrl+Shift+T` | Terminal | ``Ctrl+` `` |
| Tab berikut/sebelum | `Ctrl+Tab` / `Ctrl+Shift+Tab` | Keluar | `Ctrl+Q` |
| Pindah tab 1..9 | `Ctrl+1..9` | **Kembali (mode)** | `Alt+←` |
| Pindah mode | `Ctrl+Shift+1..9` | Siklus fokus | `F6` |

`Ctrl+Shift+1..9` hanya untuk sembilan mode pertama (Cookies, Riwayat, Dev
tidak punya shortcut). Tidak ada `Alt+→` (forward).

---

## 3. Diagnosis yang mendasari desain

1. **Satu variabel dua makna.** `sidebar_section` dulu menentukan navigasi
   *dan* isi drawer. Sekarang dipisah menjadi `Surface` + `PanelRoute`.
2. **Percabangan if/else di titik render.** Dulu menambah halaman berarti
   menambah cabang. Sekarang satu baris `MODE_TABLE` + satu struct `Screen`.
3. **State menumpuk di satu tempat.** Dulu `Shell` 77 field. Sekarang
   sub-struct per layar.
4. **Overlay = flag, bukan tumpukan.** Dulu z-order ≠ urutan Esc. Sekarang satu
   `OverlayHost`.
5. **Tanpa identitas halaman.** Dulu back/deep-link mustahil. Sekarang `id`
   mode di registry + `nyawit://`.
6. **Dokumen tanpa identitas.** Dulu request menimpa tab aktif. Sekarang
   `DocumentOrigin` membuat buka-request idempoten.

---

## 4. Model dan kontrak

### 4.1 Lima lapisan

| Lapisan | Isi | Boleh tahu | Sifat |
|---|---|---|---|
| Tokens & Theme | warna M3, tipografi, spacing, radius, shadow, 6 style | tidak tahu apa pun | stabil |
| Components | tombol, field, chip, menu, overlay primitives | tidak tahu domain | presentational |
| Screens | Home, Git, Specs, AI, Devtools, Mock, Settings | state + intent sendiri | bertukar |
| Navigation | `Navigator`, `TabNavigator`, `OverlayHost`, route | hanya route | tipis |
| Shell | rail, drawer, header, status bar | menyusun navigator + chrome | persisten |

Aturan: dependensi hanya ke bawah. Screen boleh memakai Components dan Theme;
Components tidak tahu Screen; Navigation tidak tahu isi Screen.

### 4.2 Empat kategori

| Kategori | Definisi | Aturan |
|---|---|---|
| **Page** | mengisi area utama, punya route | masuk stack mode, bisa di-back, bisa di-deep-link |
| **Workbench** | tab request | dibuka/ditutup, bukan di-push; state per dokumen |
| **Panel** | isi drawer | bukan halaman; menempel pada mode |
| **Overlay** | melayang / dock | tumpukan sendiri; Esc menutup yang teratas |

### 4.3 Kontrak `Screen`

Sumber: `app/src/navigation/screen.rs`.

| Bagian | Padanan Voyager | Di kode |
|---|---|---|
| identitas | `Screen` metadata | `ScreenIdentity { id, title, icon, shortcut, gate }` |
| model | `ScreenModel` | associated type `Model` (mis. `AiState`) |
| intent | event UI | associated type `Intent` (mis. `AiIntent`) |
| lifecycle | `onEnter` / `onDispose` | `on_enter` / `on_exit` / `on_dispose` |
| render | `Content()` | `render(&self, shell, cx) -> Div` |

Screen terdaftar di `PageScreen` + `page_screen(route)`.

### 4.4 State UI aktual

Sumber: `app/src/shell/state.rs`.

```
Shell {
    theme, container, settings, session, focus, status_*,
    nav: NavState,
    workbench: WorkbenchState,
    panels: PanelViews,
    ai: AiState,
    specs: SpecState,
    workspace: WorkspaceState,
    settings_ui: SettingsUiState,
    overlays: OverlayUiState,
    devtools: DevtoolsState,
    services: ServiceState,
}
```

| Sub-struct | Isi |
|---|---|
| `NavState` | `navigator: Navigator<SidebarSection>`, `sidebar_pref`, `viewport`, `focus_cycle`, `split_drag`, `all_tab` |
| `WorkbenchState` | `tabs: TabNavigator<Tab>`, `next_id` |
| `PanelViews` | entity collections/runner/mock/git/environments/history/cookies |
| `AiState` | api key, chat, input, status, endpoint, model |
| `SpecState` | source text, lines |
| `WorkspaceState` | registry, name/docs/vars text, collection auth/context |
| `SettingsUiState` | `Navigator<PrefSection>` + buffer teks + `active_setting` |
| `OverlayUiState` | `OverlayHost<Overlay>` + palette/notifikasi/terminal |
| `DevtoolsState` | logs, timing, frame, monitor, update receiver |
| `ServiceState` | mock servers, runner, watcher, import |

Semantik container (`screen.rs`):

- `Navigator<T>`: `push` (mengabaikan item yang sama dengan current),
  `pop` (tidak mempop root), `replace`, `can_pop`, `depth`. Riwayat dibatasi
  32; item tertua dibuang.
- `TabNavigator<T>`: `select`, `next`, `previous` (melingkar).
- `OverlayHost<T>`: `push` (memindahkan item yang sudah ada ke atas), `pop`,
  `remove`, `toggle`, `contains`, `iter`.

---

## 5. Registry route lengkap

### 5.1 Pages

| Route | id | Judul | Ikon | Gate | Restore |
|---|---|---|---|---|---|
| `Route::Home` | `home` | Home | Star | — | ya (`surface_mode`) |
| `Route::Mock` | `mock` | Mock Server | Plug | `MockServer` | ya |
| `Route::Git` | `git` | Git Studio | Code | — | ya |
| `Route::Specs` | `specs` | API Specs | Globe | — | ya |
| `Route::Ai` | `ai` | Asisten AI | Bolt | `AiAssistant` | ya |
| `Route::Devtools` | `devtools` | Devtools | Terminal | — | ya |

Isi halaman:

| Halaman | Isi utama | Intent |
|---|---|---|
| Home | overview workspace (markdown), editor docs/vars, pindah koleksi antar-workspace | simpan overview, pindah workspace |
| Mock | view feature-mock (server, route, log) | start/stop, simpan route |
| Git | view feature-git (status, stage, commit, branch, diff, stash) | perintah git |
| Specs | sumber spec file/URL, sinkron OpenAPI per koleksi | lihat spec, cek update |
| AI | chat, status, provider dari Settings | `AiIntent::{Send, Test, ApplyCode}` |
| Devtools | ringkasan frame, monitor, timing kirim, console | refresh monitor |

### 5.2 Workbench

| Route | Identitas | State | Restore |
|---|---|---|---|
| `request/{tab}` | `Tab.id` + `DocumentOrigin` | editor/response/ws/grpc + `last_response` | ya (`tab_ids`, `tab_origins`) |

### 5.3 Settings

| Route | id | Restore |
|---|---|---|
| `settings` | — (kedalaman 1) | ya |
| `settings/general` | `general` | ya (`settings_section`) |
| `settings/display` | `display` | ya |
| `settings/keybindings` | `keybindings` | ya |
| `settings/proxy` | `proxy` | ya |
| `settings/certs` | `certs` | ya |
| `settings/ai` | `ai` | ya |
| `settings/beta` | `beta` | ya |
| `settings/cache` | `cache` | ya |
| `settings/about` | `about` | ya |

### 5.4 Panels

| Panel | id | Mode pemakai |
|---|---|---|
| `PanelRoute::All` | `all` | Semua |
| `PanelRoute::Collections` | `collections` | Koleksi |
| `PanelRoute::Runner` | `runner` | Runner |
| `PanelRoute::Environments` | `environments` | Env |
| `PanelRoute::Cookies` | `cookies` | Cookie |
| `PanelRoute::History` | `history` | Riwayat |
| `PanelRoute::Context` | `context` | Home, Mock, Git, Specs, AI, Dev |

### 5.5 Overlays

| Overlay | Id render | Modal | Catatan |
|---|---|---|---|
| `Panel` | `panel-overlay` | tidak | hanya saat sidebar ciut |
| `Overflow` | `overflow-overlay` | tidak | menu aksi top bar yang tidak muat |
| `EnvMenu` | `env-menu-overlay` | tidak | |
| `StyleMenu` | `style-menu-overlay` | tidak | |
| `Settings` | `settings-overlay` | tidak | berisi nested navigator |
| `Notifications` | `notifications-overlay` | tidak | |
| `Changelog` | `changelog-overlay` | ya | |
| `About` | `about-overlay` | ya | |
| `Terminal` | — | — | dock bawah |
| `Palette` | `palette-overlay` | ya | paling atas |
| onboarding | `onboarding-overlay` | ya | **di luar stack** |

---

## 6. Alur data dan intent

```
intent (klik/keyboard)
   → dispatch satu pintu (mis. Shell::dispatch_ai)
   → update state sub-struct
   → cx.notify()
   → render murni dari state
```

Aturan:

- Render tidak melakukan I/O. HTTP, file, git, mock, AI, update check, runner
  dijalankan lewat efektor/service di luar render (`transport.rs`,
  `runner_svc.rs`, `devtools_svc.rs`, `services.rs`, `ai.rs`), hasilnya masuk
  kembali sebagai event.
- Aksi lintas layar memakai intent navigasi (`navigate`, `go_back`,
  `apply_deep_link`), bukan memanggil render layar lain.
- Satu intent boleh mengubah beberapa sub-state, tetapi tetap satu pintu.

Contoh nyata: `AiIntent` + `Shell::dispatch_ai` (satu-satunya jalan mengubah
`AiState` dari UI).

---

## 7. Kepemilikan state

| State | Pemilik | Persist |
|---|---|---|
| style tema, font size, zoom | `Settings` | ya |
| lebar sidebar, tinggi response | `Settings` | ya |
| keybinding | `Settings` | ya |
| environment aktif | `Settings` | ya |
| workspace aktif + daftar workspace | `WorkspaceState.registry` | ya (domain) |
| daftar koleksi | use case collections | ya (domain) |
| mode rail aktif (surface+panel) | `NavState.navigator` | ya (`surface_mode`) |
| sub-tab panel Semua | `NavState.all_tab` | ya (`panel_all_tab`) |
| preferensi ciut drawer | `NavState.sidebar_pref` | tidak |
| viewport, siklus fokus, drag | `NavState` | tidak |
| tab + tab aktif | `WorkbenchState.tabs` | ya (`tabs`, `active_tab`) |
| id + asal dokumen | `Tab.id`, `Tab.origin` | ya (`tab_ids`, `tab_origins`) |
| tab tertutup | `SessionState.closed_tabs` | ya (maks 10) |
| isi editor/body/auth | `EditorView` per tab | ya (snapshot `ApiRequest`) |
| sub-tab request/response | `EditorView`, `ResponseView` | tidak (D6) |
| hasil response terakhir | `Tab.last_response` | tidak |
| sesi WS / SSE / gRPC | `Tab` | tidak |
| konfigurasi runner | `SessionState.runner_configs` | ya |
| mock server berjalan | `ServiceState.mock_servers` | tidak |
| log, timing, frame | `DevtoolsState` | tidak |
| chat AI, spec, buffer settings | `AiState`, `SpecState`, `SettingsUiState` | tidak |
| query & pilihan palette | `OverlayUiState` | tidak |
| notifikasi | `OverlayUiState.notifications` | tidak |
| overlay terbuka | `OverlayUiState.host` | tidak |
| seksi Settings terakhir | `SettingsUiState.navigator` | ya (`settings_section`) |
| hasil import / error | `ServiceState` | tidak |

Aturan:

- **Hilang saat pindah halaman → milik halaman.**
- **Bertahan antar halaman → state bersama (sub-struct).**
- **Bertahan antar sesi → domain/persistensi, bukan UI state.**
- Jangan menambah field baru langsung ke `Shell`; taruh di sub-struct yang
  sesuai, atau buat sub-struct baru.

---

## 8. Navigasi, back, fokus, z-order

### 8.1 Aturan

- **Pindah mode** = `Navigator::push` (tidak menumpuk item yang sama).
- **Back** = `Alt+←` / `go_back` = `Navigator::pop`; di root tidak melakukan
  apa-apa (tidak ada fallback ke Home).
- **Esc** = `OverlayHost::pop` (overlay teratas), lalu tutup field settings.
- **Workbench di luar stack**: pindah halaman tidak menutup tab.
- **Settings** punya nested navigator; back-nya lewat tombol di sheet.
- **Overlay tidak masuk stack halaman.** Kalau butuh back/deep-link, jadikan
  page.

### 8.2 Z-order

Z-order = urutan push ke `OverlayHost`. Yang terakhir dibuka tampil paling
atas dan menerima Esc pertama. Tidak ada prioritas hard-coded selain
onboarding (di luar stack, prioritas render 40).

### 8.3 Fokus

`F6` memutar fokus editor → koleksi → response → riwayat. Fokus awal saat
aplikasi dibuka diarahkan ke editor tab pertama.

---

## 9. Responsif

| Breakpoint | Perilaku |
|---|---|
| ≥ 1280 | layout penuh; header halaman/workbench normal |
| 1100..1279 | `compact`: padding 12 px, rail 64 px |
| 880..1099 | sidebar ciut; panel drawer dibuka sebagai `Overlay::Panel` |
| < 880 | tidak diizinkan (ukuran minimum jendela) |

- Konten halaman di-scroll di wrapper sendiri (`page-scroll`); workbench
  memakai split flex (editor `flex_1`, response tinggi tetap) sehingga tidak
  ada ruang kosong mati.
- Panel response dibatasi 60% tinggi viewport agar editor tidak tenggelam.
- Top bar ramping: hanya Env + palette + overflow; aksi lain masuk menu
  `Overflow` supaya strip tab tidak tergusur.

---

## 10. Persistensi dan deep link

`SessionState` (session.yaml) menyimpan:

| Field | Isi |
|---|---|
| `tabs`, `active_tab` | snapshot request tiap tab |
| `tab_ids` | id dokumen stabil sejajar `tabs` |
| `tab_origins` | asal dokumen (`ws\u{1f}collection\u{1f}request`) |
| `surface_mode` | id mode terakhir (`all`, `home`, …) |
| `panel_all_tab` | sub-tab panel Semua terakhir |
| `settings_section` | seksi Settings terakhir |
| `closed_tabs` | tab tertutup (maks 10) |
| `recent_collections` | koleksi terakhir (maks 10) |
| `runner_configs` | konfigurasi runner tersimpan |

Tidak dipersist: overlay terbuka, sub-tab dokumen, posisi scroll, preferensi
ciut drawer.

Deep link (`domain/src/model/deeplink.rs`):

```
nyawit://workspace/{ws}/page/{route}
nyawit://workspace/{ws}/collection/{c}/request/{r}
nyawit://settings/{section}
```

- Segmen di-percent-decode; bentuk tidak dikenal → `None`.
- Sumber: argumen CLI saat aplikasi dibuka, dan input command palette yang
  diawali `nyawit://`.
- Restore sesi = `surface_mode` + tab + panel + seksi Settings; deep link
  dipakai untuk tujuan eksplisit (bukan pengganti restore).

---

## 11. Risiko dan gap yang tersisa

| # | Status | Hal |
|---|---|---|
| R1 | ✅ tertutup | Drawer hilang < 1100 → `Overlay::Panel` (D2) |
| R2 | ✅ tertutup | Tab bar inert di halaman → `render_page_header` (D4) |
| R3 | ✅ tertutup | Gate beta diam → halaman "fitur nonaktif" (D3) |
| R4 | ❌ terbuka | Onboarding tidak bisa ditutup lewat Esc/scrim (di luar stack) |
| R5 | ✅ tertutup | Flag overlay bersamaan → `OverlayHost` |
| R6 | ✅ tertutup | `Shell` 77 field → sub-struct per layar |
| R7 | ✅ tertutup | Request tanpa identitas → `DocumentOrigin` |
| G1 | ❌ terbuka | Esc di sub-seksi Settings menutup seluruh sheet, bukan pop nested navigator |
| G2 | ❌ terbuka | Alt+← hanya untuk mode; tidak ada back untuk nested Settings |
| G3 | ❌ terbuka | Tidak ada `Alt+→` (forward) walau stack menyimpan riwayat |
| G4 | ❌ terbuka | Root mode tidak di-reset ke Home saat back di root (no-op) |
| G5 | ⚠️ perlu diuji | Restore `surface_mode` yang menunjuk gate mati → tampil halaman nonaktif (bukan crash) |

Catatan G1: Esc saat ini memanggil `host.pop()` lebih dulu, sehingga sheet
Settings tertutup walau sedang berada di `settings/proxy`. Tombol
"← Semua pengaturan" tetap berfungsi. Ini inkonsistensi perilaku, bukan bug
kritis.

---

## 12. Rencana lanjutan

### 12.1 Sudah diterapkan (v1.2.0)

| Tahap | Hasil |
|---|---|
| 1 | Registry `MODE_TABLE`, gate beta eksplisit, tab bar sembunyi, `Ctrl+Shift+1..9` |
| 2 | `main.rs` dipecah per tanggung jawab; state `Shell` per layar |
| 3 | Drawer per rail, panel Semua bertab, panel overlay saat ciut, top bar overflow |
| 4 | `OverlayHost` + satu urutan Esc |
| 5 | `WorkbenchState` + identitas dokumen + buka request idempoten |
| 6 | Settings nested + restore surface/panel/seksi + deep link |
| + | Voyager (`Screen`/`ScreenModel`/`Navigator`/`TabNavigator`), komponen struct `pkg/ui` |

### 12.2 Berikutnya (berurutan)

| # | Pekerjaan | Kriteria selesai |
|---|---|---|
| 1 | G1: Esc di Settings mem-pop nested navigator sebelum menutup sheet | Esc di `settings/proxy` → daftar seksi; Esc lagi → tutup |
| 2 | G2/G3: back/forward konsisten (nested Settings, `Alt+→`) | back/forward berperilaku sama di mode dan Settings |
| 3 | R4: onboarding bisa ditutup lewat Esc/scrim atau dijadikan page | pengguna baru tidak terpaku pada satu tombol saja |
| 4 | G4: tentukan perilaku back di root | no-op (didokumentasikan) atau kembali ke `all` |
| 5 | Uji restore + deep link end-to-end | buka app = kondisi terakhir; `nyawit://` membuka tujuan |
| 6 | Sisa audit non-UI | CLI dipecah, error `String` → tipe, dua jalur orkestrasi disatukan |

Urutan ini penting: jangan menambah halaman baru sebelum perilaku back/Esc
konsisten, karena setiap halaman baru akan mewarisi inkonsistensinya.

---

## 13. Aturan menambah halaman

Checklist (semua wajib):

1. Tambah satu baris di `MODE_TABLE` (`app/src/navigation/route.rs`) dengan `id`,
   `label`, `icon`, `surface`, `panel`, `gate`, `shortcut`.
2. Tambah varian `Route` + `Route::label/gate`.
3. Buat struct screen + `impl Screen` (`app/src/navigation/screen.rs` atau modul
   screen-nya), daftarkan di `PageScreen` + `page_screen`.
4. Tambah sub-struct state di `state.rs` bila layar butuh state sendiri;
   jangan menaruhnya di `Shell`.
5. Tambah intent + satu pintu dispatch bila ada aksi.
6. Tambah `on_enter`/`on_exit` bila ada efek saat masuk/keluar.
7. Tambah `PanelRoute` baru hanya kalau isinya memang panel drawer.
8. Perbarui dokumen ini (§5 dan §7) di commit yang sama.

Yang **tidak** boleh:

- Menambah `if section == …` baru di `render.rs`.
- Menambah field bool `*_open` baru; gunakan `OverlayHost`.
- Membuat overlay yang butuh back/deep-link.
- Menyimpan state layar di `Shell` langsung.

---

## 14. Pemetaan Compose/Voyager

| Voyager | Implementasi di sini |
|---|---|
| `class XScreen : Screen` | struct + `impl Screen` (`screen.rs`) |
| `ScreenModel` | associated type `Model` (`AiState`, `SpecState`, `DevtoolsState`, `WorkspaceState`, `SettingsUiState`, `ServiceState`, `PanelViews`) |
| intent | associated type `Intent` (mis. `AiIntent`) + `dispatch_*` |
| `Navigator` | `Navigator<T>` + `NavState.navigator` |
| `TabNavigator` | `TabNavigator<Tab>` di `WorkbenchState` |
| nested `Navigator` | `Navigator<PrefSection>` di `SettingsUiState` |
| dialog host | `OverlayHost<Overlay>` |
| lifecycle | `on_enter` / `on_exit` / `on_dispose` |
| komponen class | `pkg/ui/src/component.rs`: `Button`, `NavRailItem`, `Chip`, `SectionTitle`, `EmptyState`, `Field` di atas trait `Component` |
| `Content()` | `Screen::render(&self, shell, cx)` |
| rekombinasi | `cx.notify()` |

---

## 15. Lampiran: file dan tanggung jawab

Sumber: setelah refactor v1.2.0.

| File | Baris | Tanggung jawab |
|---|---:|---|
| `app/src/main.rs` | 121 | entry point, buka window, argumen deep link |
| `app/src/shell/bootstrap.rs` | 423 | konstruksi `Shell`, wiring container |
| `app/src/shell/root_render.rs` | 344 | render akar: rail + drawer + main + overlay |
| `app/src/navigation/route.rs` | 277 | `MODE_TABLE`, `Route`, `Surface`, `PanelRoute`, gate |
| `app/src/navigation/screen.rs` | 333 | trait `Screen`, `Navigator`, `TabNavigator`, `OverlayHost`, registri screen |
| `app/src/shell/state.rs` | 371 | sub-struct state per layar, `Overlay`, `Tab` |
| `app/src/screens/home_specs.rs` | 434 | navigasi, lifecycle, gate, deep link |
| `app/src/screens/secondary_pages.rs` | 358 | render halaman (home/specs/ai/devtools/about) |
| `app/src/panels/rail_drawer.rs` | 476 | rail + drawer + panel body |
| `app/src/workbench/tabbar.rs` | 223 | tab bar, top actions, page header, setting field |
| `app/src/workbench/documents.rs` | 455 | tab, buka/tutup dokumen, load request |
| `app/src/overlays/render.rs` | 482 | isi overlay (env/style/notif/about/palette/… ) |
| `app/src/shell/actions.rs` | 554 | dispatch `AppAction`, keyboard root, palette |
| `app/src/settings/render.rs` | 91 | kerangka sheet settings + navigator |
| `app/src/settings/service.rs` | 333 | persist/load settings, commit field |
| `app/src/settings/sections_*.rs` | 482 + 363 | isi tiap seksi Preferences |
| `app/src/workbench/transport.rs` | 440 | kirim request, SSE, WS, gRPC |
| `app/src/workspace/persistence.rs` | 602 | import, watcher, autosave, cache |
| `app/src/panels/runner_service.rs` | 217 | runner + bridge |
| `app/src/screens/ai_service.rs` | 183 | intent + dispatch AI |
| `app/src/screens/devtools_service.rs` | 148 | metrik, monitor, update |
| `app/src/workspace/operations.rs` | 360 | workspace, pindah koleksi |
| `app/src/ui.rs` | 209 | helper UI aplikasi (status bar, settings panel, toggle) |
| `app/src/di.rs` | 138 | container DI |
| `pkg/ui/src/component.rs` | 248 | komponen struct + trait `Component` |
| `pkg/ui/src/components.rs` | 1052 | komponen fungsi bersama |
| `pkg/ui/src/style.rs` | 1772 | kontrak `ThemeStyle` + 6 style |
| `pkg/ui/src/theme.rs` | 311 | token warna/tipografi/spacing |
| `pkg/ui/src/icons.rs` | 473 | ikon vektor |
| `pkg/feature/*` | — | view per fitur (editor, response, collections, …) |
| `domain/src/model/session.rs` | 128 | `SessionState` (persistensi sesi) |
| `domain/src/model/deeplink.rs` | 87 | parse `nyawit://` |
| `domain/src/model/models.rs` | — | `Settings`, `ApiRequest`, `Collection` |
| `docs/AUDIT.md` | 120 | audit kode + status refactor |
| `docs/UI-MAP.md` | — | dokumen ini |

---

## 16. Definisi selesai

Peta ini dianggap sudah diterapkan sepenuhnya kalau:

1. Menambah halaman = satu baris registry + satu modul screen, tanpa cabang
   baru di `render()`.
2. Surface dan panel tidak pernah ditentukan implisit oleh mode.
3. Overlay dikelola satu tumpukan dengan satu urutan Esc.
4. Back, Esc, dan restore berperilaku konsisten di semua halaman **dan** di
   nested Settings (G1–G3 tertutup).
5. State halaman hilang saat pindah halaman; state bersama bertahan; state
   sesi tersimpan di domain.
6. Tidak ada field UI baru di `Shell` tanpa alasan yang tercatat di sini.

---

## 17. Bukan tujuan dokumen ini

- Menentukan visual/animasi transisi.
- Mengganti framework (GPUI tetap dipakai).
- Menulis kode atau refactor.
- Menentukan isi fitur per halaman (lihat `docs/USER-GUIDE.md`).
