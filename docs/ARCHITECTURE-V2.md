# Arsitektur v2 — Nyawit API (rebuild bersih, repo sama)

Status: **proposal untuk disetujui Tuan** · Target rilis pertama: `2.0.0-alpha.1`
Basis audit: working tree v1.4.0 (commit `eec1ecf`), 58.921 baris Rust,
15 crate workspace + 2 crate mati di luar workspace, 192 test.
Dokumen ini tidak mengubah kode; ia adalah kontrak yang dipakai selama
rebuild. Standar visual tetap `docs/UI-STANDARDS.md`, paritas fungsi tetap
`docs/PARITY.md`, katalog komponen tetap `docs/COMPONENTS.md`.

## 1. Keputusan inti

1. **Repo, riwayat, tag, dan format data dipertahankan.** Rebuild terjadi
   di repo ini, bukan repo baru. Format YAML pengguna
   (`*.nyawit.yaml`, `*.nyawit-env.yaml`, settings/history/session YAML)
   **tidak berubah** — data Tuan dari v1.x harus terbuka apa adanya di v2.
   Kontrak CLI (nama binary, subcommand, flag, exit code) juga tidak berubah.
2. **Yang ditulis ulang adalah lapisan UI, bukan fondasinya.** Audit
   membuktikan domain/core/migration sehat dan teruji; yang berantakan
   adalah shell + feature + separuh `pkg/ui`. Maka: fondasi dipakai ulang
   setelah review, UI lama **dihapus** dan dibangun ulang di atas kontrak
   baru — bukan ditambal ronde demi ronde lagi.
3. **Versi `2.0.0-alpha.N`** selama rebuild; API internal boleh breaking
   (alias kompatibilitas v1 dibuang), yang tidak boleh breaking hanya
   format data dan CLI di poin 1.
4. **Satu bahasa pola di semua lapisan**, sama seperti repo Kotlin Tuan:
   contract (trait) → implementasi (struct + impl) → use case
   (struct + `execute()`) → Screen (struct + `impl Screen`) → komponen
   (struct props + `impl Component`). Menambah halaman = satu class Screen
   baru + satu baris registry. Menambah komponen = satu struct baru.
   Tidak ada cabang if/else render yang tumbuh di shell.

## 2. Diagnosis v1.4.0 (bukti, bukan kesan)

| Lapisan | Baris | Test | Vonis |
|---|---:|---:|---|
| `domain` | 13.267 | ±70 | Sehat. Murni (tanpa reqwest/tokio/GPUI), contract + use case jelas. |
| `core` | 8.366 | ±35 | Sehat. Implementasi contract; scripting/transport teruji. |
| `pkg/migration` | 7.150 | ±30 | Sehat. Konverter murni di atas model domain. |
| `pkg/cli` | 2.433 | 0 | Fungsi jalan, struktur buruk: `main.rs` 2.316 baris, 18 subcommand satu file. |
| `pkg/ui` | 7.199 | ±15 | Dua lapisan bertumpuk: 78 fungsi bebas `components.rs` (1.840) + `style.rs` 2.597, lalu wrapper struct `component.rs` (466) yang hanya membungkus sebagian. |
| `app` | 7.363 | 0 | Shell menanggung semua: state, dispatch, persistensi, transport, navigasi. |
| `pkg/feature/*` | ±11.500 | ±10 | Tiap View monolit state+keyboard+codec+render; 0 test di kebanyakan feature. |
| `pkg/feature/{mock,git}` | 1.596 | 0 | Sudah dikeluarkan dari workspace (Ronde 7) — kode mati yang masih tinggal di repo. |

Masalah struktural yang membuat UI sulit diperbaiki inkremental:

- **Kontrak Screen palsu.** `app/src/navigation/screen.rs`: trait `Screen`
  punya `Model`/`Intent`, tetapi tidak pernah dipakai — satu-satunya
  implementasi (`SettingsScreen`) me-render lewat `shell.render_settings(cx)`
  dan `Intent = ()`. Render menerima `&Shell`, jadi screen tidak punya
  state sendiri; semua state tetap di `Shell` (sub-struct per layar memang
  sudah ada, tetapi kepemilikannya tetap satu god object).
- **`use crate::*` di semua modul app** dan `main.rs` sebagai hub re-export
  ±60 nama. Tidak ada batas modul; file dipecah mekanis, bukan per fungsi.
- **Feature crate memaksa semua jadi `pub`.** Karena tiap feature crate
  terpisah, event enum menjadi API publik, `Theme` disalin sebagai field
  ke setiap View dan dipropagasi manual, dan tiap panel menyimpan salinan
  datanya sendiri (tiga salinan `Vec<Collection>`: collections/runner/mock).
  Setter pengganti-vec menghapus seleksi/draft pengguna; identitas baris
  memakai indeks.
- **Editor mengurai `ApiRequest` jadi ±25 `String`** (params/headers/vars/
  auth/body/script/assertions/docs/settings sebagai teks) lalu merakitnya
  lagi di `build_request()`. Round-trip ini rawan kehilangan field dan
  membuat validasi/dirty-tracking tidak jujur.
- **Event flow satu arah ke shell, lalu shell melakukan segalanya.**
  Feature `cx.emit(...)` → shell subscribe → shell yang menyimpan,
  mengirim, menavigasi, membuka file dialog. Feature tidak bisa dites
  tanpa shell; shell tidak bisa dites sama sekali (0 test di `app`).
- **Async ad-hoc.** Tiap aksi latar: `std::thread::spawn` + `Runtime::new()`
  + `block_on` + channel `mpsc` + loop polling `try_recv` di `cx.spawn`
  (WebSocket, SSE, runner, update check masing-masing menulis polanya
  sendiri). Pembatalan memakai `Arc<AtomicBool>` manual.
- **Dua orkestrasi pengiriman.** Use case domain (`SendRequestUseCase`,
  `RunCollectionUseCase`) vs `ScriptedRunner` di core yang mengorkestrasi
  script+transport sendiri; CLI sebagian bypass contract (fungsi bebas
  WS/SSE/GraphQL, `Storage` langsung). Container DI diduplikasi di
  `app/src/di.rs` dan `pkg/cli/src/di.rs`.
- **Sisa fitur mati.** UI Home/Git/Specs/AI/Devtools/Mock sudah dihapus
  sejak v1.3.0, tetapi model domain (`ai.rs`, `git.rs`, `mock.rs`),
  service core (`ai.rs`, `git.rs`, `mock_server.rs`), dan feature crate
  mock/git masih ada. Kode yang tidak punya permukaan hidup tetap harus
  dikompilasi, dibaca, dan dijaga.
- **Error `String` di mana-mana** dan error simpan yang ditelan
  (`let _ =`) — kegagalan persistensi tidak pernah sampai ke pengguna.

Yang **sudah benar** dan dipertahankan sebagai fondasi: dependency
inversion domain→contract→core, format YAML saja, token visual hasil ukur
Bruno di `UI-STANDARDS.md`, `Navigator`/`TabNavigator`/`OverlayHost`
sebagai struct murni, ikon vektor, logika text-edit murni yang teruji,
dan disiplin publish gate.

## 3. Prinsip arsitektur v2

1. **Grouped by function, bukan by layer teknis di dalam UI.** Folder =
   fungsi pengguna (collections, editor, response, settings…), di dalamnya
   file per peran (`model.rs`, `intent.rs`, `view.rs`, `components.rs`).
   Di fondasi, grouping tetap per peran Kotlin (model/contract/service/
   usecase; repository/transport/service) karena itu sudah terbukti.
2. **Satu sumber kebenaran per data.** Collection/environment/history/
   cookie/settings hanya hidup di satu store; panel dan screen memegang
   *id + state UI efemeral* (seleksi, draft, scroll, fokus), tidak pernah
   salinan `Vec<Collection>`.
3. **State mengalir satu arah:** event UI → `Intent` → `Model::update`
   (murni, bisa dites tanpa GPUI) → `Effect` → service aplikasi (async,
   I/O) → `Intent` hasil → state berubah → `cx.notify()` → render.
   Render tidak melakukan I/O, tidak membaca disk, tidak mengkloning data
   besar, dan tidak memutuskan navigasi.
4. **Props turun, intent naik.** Komponen menerima props; ia tidak tahu
   tipe parent-nya. Handler dipasang parent lewat closure
   (`cx.listener`), bukan komponen yang mengimpor shell.
5. **Tema adalah Global GPUI**, bukan field yang disalin ke tiap View.
   Komponen membaca tema dari `cx`; ganti style/zoom = satu
   `cx.set_global` + notify, tanpa propagasi manual.
6. **Async satu runtime, satu pola.** Satu runtime tokio dimiliki
   container; pekerjaan latar di-spawn ke sana, hasilnya kembali lewat
   `Task` GPUI. Membatalkan = membuang `Task`/token, bukan flag atomik.
   Tidak ada `thread::spawn` + `block_on` per aksi lagi.
7. **Batas modul ditegakkan compiler + aturan review:** tidak ada
   `use crate::*`, tidak ada file >600 baris (target), tidak ada fungsi
   render >150 baris, tidak ada `Result<_, String>` di API baru, tidak
   ada komentar inline (doc comment hanya untuk API publik, sesuai
   standar nyawit-skill Tuan).
8. **Fitur mati dihapus, bukan disembunyikan.** Kalau tidak ada permukaan
   UI-nya di v2, model/service/crate-nya ikut pergi. Riwayat git adalah
   arsipnya; menghidupkan lagi = mengambil dari tag lama dengan sadar.

## 4. Struktur crate v2: 15 + 2 → 6

Feature crate terpisah adalah akar beberapa penyakit di §2 (semua `pub`,
tema disalin, event jadi API). Di v2 feature menjadi **modul di dalam
crate `app`** — batasnya ditegakkan aturan modul (§3.7) dan visibilitas
`pub(crate)`/`pub(super)`, bukan batas crate. Compile ulang satu crate
±15 ribu baris UI masih cepat; yang hilang adalah permukaan publik paksa.

```
nyawit-api-rust/
├── Cargo.toml                  # workspace 6 crate, version 2.0.0-alpha.1
├── domain/                     # MURNI: model, contract, service, usecase
│   └── src/{model,contract,service,usecase}/
├── core/                       # INFRA: implementasi contract (nyawit-core)
│   └── src/{repository,transport,service,container.rs}/
├── migration/                  # konverter format (dulu pkg/migration)
│   └── src/{bruno,postman,openapi,insomnia,wsdl,curl,yaml,codegen,…}/
├── ui/                         # design system GPUI, tanpa domain (dulu pkg/ui)
│   └── src/{theme,style,icons,component/,textedit,variables}/
├── app/                        # desktop GPUI: shell + screen + panel (modul)
│   └── src/
│       ├── main.rs             # tipis: logging, deep link, buka window
│       ├── di.rs               # composition root desktop (tipis, §8)
│       ├── shell/              # window, layout akar, drawer host,
│       │                       #   overlay host, palette, notifikasi,
│       │                       #   status bar, title bar
│       ├── navigation/         # Route, Navigator, TabNavigator,
│       │                       #   OverlayHost, registry screen
│       ├── state/              # WorkspaceStore, Document, SettingsStore
│       ├── services/           # transport, persistensi/autosave,
│       │                       #   watcher, import/export, update check
│       ├── workbench/          # tab dokumen + layar dokumen request
│       ├── editor/             # editor request (sub-screen dokumen)
│       ├── response/           # panel response (sub-screen dokumen)
│       ├── panels/             # collections, environments, cookies,
│       │                       #   history, runner (isi drawer)
│       └── screens/            # settings (+ nested navigator), about
├── cli/                        # binary CLI (dulu pkg/cli), per subcommand
│   └── src/{main.rs,commands/,di.rs}/
├── examples/  packaging/  docs/  .github/     # dipertahankan
└── (pkg/ dihapus seluruhnya setelah isinya pindah/dihapus)
```

Aturan dependensi (tidak boleh dilanggar, dicek review + `cargo tree`):

```
domain  ←  migration
domain  ←  core        (core juga ← migration, seperti sekarang)
ui      ←  app         (ui tidak tahu domain/core)
domain, core, migration, ui  ←  app
domain, core, migration      ←  cli   (cli tidak tahu ui/app)
```

Di dalam `app`, arah impor antar-modul: `shell` boleh mengimpor semua;
`workbench`/`panels`/`screens` boleh mengimpor `state`, `navigation`,
`services` (lewat trait `Effect` saja, §7), dan `ui`; **antar-panel dan
antar-screen tidak saling mengimpor** — komunikasi lewat `WorkspaceStore`
dan `Intent`/`Effect`. `editor`/`response` hanya diimpor `workbench`.

Alternatif yang ditolak: mempertahankan crate per feature dengan kontrak
baru. Ditolak karena biaya `pub`-nya struktural (bukan soal disiplin),
dan karena GPUI sendiri (Zed) memisahkan crate per *lapisan/fungsi besar*,
bukan per panel. Bila compile `app` kelak terasa lambat, modul yang paling
stabil (`panels/`, `editor/`) bisa diangkat jadi crate lagi tanpa mengubah
kontraknya — kontrak v2 memang dirancang tidak bergantung batas crate.

## 5. Kontrak Screen ala Voyager di GPUI

Pemetaan Voyager (Kotlin) → Rust/GPUI, ditegakkan sebagai kontrak nyata
(bukan dokumentasi aspirasi seperti v1):

| Voyager | v2 (GPUI) |
|---|---|
| `class FooScreen : Screen` | `struct FooScreen` + `impl Screen` + `impl Render` |
| `ScreenModel` | `FooModel` — struct state murni, `update(intent) -> Vec<Effect>` |
| intent / event UI | `enum FooIntent` — satu-satunya pintu mutasi model |
| `Content()` composable | `Render::render(&mut self, window, cx)` — murni dari model |
| `Navigator.push/pop/replace` | `Navigator<Route>` di shell (§6) |
| `TabNavigator` | `TabNavigator<DocumentId>` di workbench |
| dialog/bottom-sheet host | `OverlayHost<Overlay>` di shell |
| lifecycle `onDispose` dll | `on_enter` / `on_exit` / `on_dispose` di trait `Screen` |
| `rememberScreenModel` | model dimiliki Entity screen; hidup selama screen di stack |
| nested navigator | Settings punya `Navigator<PrefSection>` sendiri |

Kontraknya (tinggal di `app/src/navigation/screen.rs`):

```rust
/// Satu layar = satu class. Model memegang state, Intent adalah
/// satu-satunya cara mengubahnya, Effect adalah satu-satunya cara
/// menyentuh dunia luar (navigasi, disk, jaringan).
pub(crate) trait Screen: Render {
    type Model;
    type Intent;
    type Effect;

    fn identity() -> ScreenIdentity;           // id stabil, judul, ikon
    fn model(&self) -> &Self::Model;
    fn on_enter(&mut self, cx: &mut Context<Self>) {}
    fn on_exit(&mut self, cx: &mut Context<Self>) {}
    fn on_dispose(&mut self, cx: &mut Context<Self>) {}
    /// Pintu dispatch: update model, jalankan effect, notify.
    fn dispatch(&mut self, intent: Self::Intent, cx: &mut Context<Self>);
}
```

Dan modelnya selalu berbentuk sama, di file terpisah dari render:

```rust
// panels/collections/model.rs — TANPA gpui, bisa dites unit biasa.
pub(crate) struct CollectionsModel { /* seleksi, pencarian, draft */ }
pub(crate) enum CollectionsIntent { Select(RequestId), Rename(..), … }
pub(crate) enum CollectionsEffect { OpenDocument(..), Persist(..), … }

impl CollectionsModel {
    pub(crate) fn update(&mut self, intent: CollectionsIntent)
        -> Vec<CollectionsEffect> { /* murni: tanpa I/O, tanpa cx */ }
}
```

Aturan yang membuat kontrak ini nyata, bukan hiasan:

- **Model tidak mengimpor GPUI.** `model.rs` hanya tahu domain + std.
  Semua logika layar (seleksi, validasi, transisi state) dites sebagai
  fungsi murni: `model.update(intent)` → assert state + effect.
- **View tidak memutasi apa pun selain lewat `dispatch`.** Handler klik/
  keyboard di `view.rs` hanya menerjemahkan event GPUI menjadi `Intent`.
- **Effect dieksekusi di satu tempat** (`services/` + shell untuk
  navigasi/overlay). Screen tidak memanggil repository/transport langsung.
- **Registry, bukan if/else.** `navigation/registry.rs` memetakan
  `Route` → factory screen + identitas (id deep-link, label, ikon,
  shortcut). Menambah screen = folder baru + satu baris registry;
  shortcut/palette/deep-link/restore membaca tabel yang sama sehingga
  tidak bisa desync (pola `MODE_TABLE` v1 yang sudah benar, digeneralisasi).
- Screen yang berupa panel drawer dan sub-screen dokumen memakai kontrak
  yang sama; bedanya hanya siapa host-nya (drawer host / workbench).

Struktur folder satu screen/panel (grouped by function):

```
panels/collections/
├── mod.rs        # re-export publik modul: CollectionsPanel, Intent, Effect
├── model.rs      # CollectionsModel + update() murni + test
├── intent.rs     # Intent/Effect (bila besar; kecil boleh di model.rs)
├── view.rs       # impl Screen + impl Render (hanya dispatch + layout)
└── components.rs # komponen lokal panel ini (baris tree, menu konteks)
```

## 6. Kontrak komponen

Dua jenis komponen, tidak ada jenis ketiga:

1. **Komponen stateless = struct props + `impl Component`.** Ini arah
   `pkg/ui/src/component.rs` v1 yang benar, dijadikan satu-satunya jalur:
   lapisan fungsi bebas `components.rs` **dihapus** setelah isinya
   dipindah menjadi struct. Props di struct, builder method mengembalikan
   `Self`, `render(&self, cx) -> impl IntoElement`. Tema dibaca dari
   Global, bukan parameter yang disalin pemanggil.
2. **Komponen stateful = Entity class** dengan Model/Intent sendiri,
   kontrak sama seperti Screen dalam skala kecil: `TextField`,
   `CodeField` (body/script, highlight variabel), `KvTable`,
   `TreeView`, `Select`, `Tabs`. State-nya (kursor, seleksi, scroll,
   fokus) milik komponen; nilai domain-nya milik parent lewat props +
   intent `Changed`. Logika text-edit murni v1 (`textedit.rs`, teruji)
   dipakai ulang di dalam `TextField`/`CodeField`.

```rust
pub trait Component {
    type Output: IntoElement;
    fn render(&self, cx: &App) -> Self::Output;
}
```

- Handler aktivasi dipasang parent: komponen mengembalikan elemen
  stateful, parent memasang `on_click(cx.listener(...))` yang
  men-dispatch Intent parent. Komponen tidak pernah tahu Intent parent.
- Setiap komponen interaktif wajib memenuhi matriks state
  `UI-STANDARDS.md` (default/hover/pressed/focus-visible/disabled/
  selected) dan aktivasi keyboard Enter/Space — ditegakkan di renderer
  bersama (`focusable()`, `apply_disabled()` v1 dipakai ulang), bukan
  diingat-ingat tiap pemanggil. Handler tetap memeriksa kondisi disabled
  yang sama (GPUI tidak memblokir klik).
- **Style adalah bahasa komponen, bukan ganti warna** (seperti
  launcher-tv): trait `ThemeStyle` dengan renderer per keluarga komponen
  (button, field, tab, nav, card, backdrop, …); implementasi default
  diturunkan dari `StyleTokens`, style menimpa hanya yang bahasanya memang
  beda. `match` registry style exhaustive: style baru tidak bisa
  terdaftar sebelum semua komponennya terdefinisi. Fitur/screen dilarang
  meng-hardcode komponen Material langsung melewati kontrak ini.
- Komponen bersama hanya masuk `ui/` bila dipakai ≥2 fungsi; sisanya
  tinggal di `components.rs` fungsi pemiliknya. Ini mencegah `ui/`
  kembali jadi tempat sampah 1.840 baris.

## 7. State management & event flow

### 7.1 Kepemilikan state (satu sumber kebenaran)

| State | Pemilik | Isi | Siapa membaca |
|---|---|---|---|
| Workspace | `Entity<WorkspaceStore>` (`state/`) | collections, environments + aktif, history, cookies, registry workspace | panel, workbench, runner — lewat `read(cx)`, mutasi hanya via Intent store |
| Settings | di dalam `WorkspaceStore` | `Settings` domain + sesi restore | semua (tema diturunkan ke Global) |
| Tema | GPUI Global `Theme` | style aktif, palet, skala | semua komponen |
| Dokumen | `Entity<Document>` per tab (`state/`) | draft `ApiRequest` terstruktur, origin, dirty, response terakhir, state sesi transport | editor + response tab itu |
| Layar/panel | Model screen itu | seleksi, pencarian, draft form, scroll, fokus | view-nya sendiri |
| Navigasi | shell | `Navigator<Route>`, `TabNavigator<DocumentId>`, `OverlayHost<Overlay>` | shell + registry |
| Efemeral global | shell | notifikasi, palette query, status bar | shell |

Konsekuensi yang disengaja:

- Panel collections **tidak lagi** menyimpan `Vec<Collection>`; ia membaca
  store dan menyimpan `selected: Option<RequestId>`. Runner dan panel lain
  membaca store yang sama — tiga salinan v1 hilang, desync mustahil.
- Identitas memakai id stabil (`CollectionId`/`RequestId` dari nama +
  path folder, atau id yang dipersist), bukan indeks vec. Mengganti isi
  store (watcher file berubah, import selesai) tidak menghapus seleksi
  atau draft pengguna.
- **Draft dokumen terstruktur, bukan 25 string.** `Document` memegang
  `ApiRequest` apa adanya; editor mengedit field-nya lewat Intent
  (`SetMethod`, `SetUrl`, `SetHeader{index,..}`, `SetBodyText`, …).
  Teks hanya menjadi sumber kebenaran di tempat teks memang kebenarannya
  (body raw, script, docs) — di sana `CodeField` memegang teks dan
  menulis balik ke draft saat berubah. Codec teks↔struktur (auth lines,
  KV bulk, assertions lines) tetap ada sebagai fungsi murni domain
  untuk mode bulk-edit, dengan test round-trip wajib; ia bukan lagi
  jalur utama penyimpanan state editor.
- Persistensi adalah Effect: store/document menandai kotor, service
  persistensi menulis dengan debounce + tulis atomik (tmp + rename),
  kegagalan menjadi notifikasi error — tidak ada lagi `let _ =`.

### 7.2 Event flow (satu pola untuk semua)

```
klik / keyboard / menu
  → view menerjemahkan jadi Intent
  → screen.dispatch(intent)
      → model.update(intent) -> Vec<Effect>     (murni, teruji)
      → effect navigasi/overlay  → shell (Navigator/OverlayHost)
      → effect data              → WorkspaceStore intent
      → effect I/O               → services/ (async)
                                      → hasil kembali sebagai Intent
                                        ke screen/document/store asal
      → cx.notify() → render ulang dari model
```

- **Tidak ada `EventEmitter` feature→shell lagi.** Komunikasi naik adalah
  `Effect` yang dieksekusi host; komunikasi turun adalah props saat
  render + membaca store. Subscription GPUI hanya dipakai untuk
  mengamati store/document (`cx.observe`) agar panel ikut render ulang
  saat data berubah — bukan sebagai bus event aplikasi.
- **Keyboard memakai action GPUI** (`actions!` + `KeyBinding` + key
  context per screen), dipetakan dari model keybinding domain yang sudah
  ada. Handler `KeyDownEvent` manual per View dihapus; chord yang sama
  menggerakkan menu, palette, dan shortcut karena semuanya membaca
  registry `AppAction` yang sama.
- **Fokus adalah bagian dari navigasi:** masuk screen/overlay menyimpan
  fokus sebelumnya, keluar mengembalikannya; Esc selalu menutup overlay
  teratas dulu (urutan stack = urutan z = urutan Esc, seperti
  `OverlayHost` v1 yang sudah benar).
- **Sesi streaming (WebSocket/SSE/gRPC/runner)** dimiliki service
  transport per dokumen: satu `Task` GPUI yang mengonsumsi stream async
  dari core dan men-dispatch Intent log/hasil ke `Document`. Menutup tab
  atau menekan Stop membuang Task = membatalkan sesi. Pola
  thread+mpsc+polling+`AtomicBool` v1 dihapus seluruhnya.

### 7.3 Async & runtime

Satu runtime tokio dibuat di composition root dan dimiliki container;
service men-spawn pekerjaan jaringan/file ke sana dan mengembalikan
hasil lewat future yang di-await `cx.spawn`. Use case domain tetap
`async fn execute()`; tidak ada `block_on` di thread UI, tidak ada
runtime baru per aksi. Script `bru.*` (QuickJS, sinkron, berbatas waktu)
dijalankan di thread pool runtime (`spawn_blocking`), bukan thread UI.

## 8. DI / composition root

Container diduplikasi v1 (`app/src/di.rs` ≈ `pkg/cli/src/di.rs`) diganti
satu builder bersama di `core/src/container.rs`:

```rust
pub struct Container { /* repository, transport, use case ter-wiring */ }
impl Container {
    pub fn open(options: ContainerOptions) -> Result<Self, StorageError>;
}
pub struct ContainerOptions {
    pub storage: StoragePolicy,   // Required (CLI) | Optional (desktop)
    pub workspace: Option<String>,
}
```

- Binding contract→implementasi tetap eksplisit di satu tempat (setara
  modul Hilt/Koin); use case menerima contract lewat constructor
  injection; wiring salah = error compile.
- `app/src/di.rs` dan `cli/src/di.rs` menjadi tipis: memilih policy +
  menambah yang khas permukaan itu (runtime tokio + service desktop;
  parsing argumen CLI).
- Orkestrasi pengiriman disatukan: alur pre-script → kirim → post-script
  → tests/assertions menjadi satu use case domain
  (`SendRequestUseCase` diperluas / `ExecuteRequestUseCase`) yang
  menerima contract `HttpTransport` + `ScriptEngine`. `ScriptedRunner`
  core turun pangkat menjadi implementasi pendukung atau dihapus;
  desktop dan CLI menjalankan jalur yang persis sama.
- Field container yang tidak dipakai dihapus, bukan diberi
  `#[allow(dead_code)]` sebagai "binding masa depan".

## 9. Keputusan reuse vs rewrite per modul

Legenda: **Reuse** = dipakai apa adanya (pindah path saja) ·
**Reuse+review** = dipakai setelah review & penyesuaian terbatas ·
**Rewrite** = ditulis ulang (pengetahuan/token/test lama dipakai,
kode tidak) · **Delete** = dihapus dari repo (hidup di riwayat git).

### 9.1 Fondasi

| Modul | Baris | Keputusan | Alasan |
|---|---:|---|---|
| `domain/model/*` | ±6.500 | Reuse+review | Model + serde YAML adalah kontrak data pengguna; mengubahnya = risiko data. Review: pecah `models.rs` (1.887) per fungsi (`request.rs`, `collection.rs`, `settings.rs`, `auth.rs`, `body.rs`), tambah id stabil, buang alias re-export lama di `lib.rs`. |
| `domain/model/{ai,git,mock}.rs` | 1.027 | **Delete** | Permukaan UI-nya sudah dihapus v1.3.0; keputusan D2 (§12). |
| `domain/model/actions.rs` (keybinding/palette) | 685 | Reuse+review | Model murni + teruji; dipetakan ke action GPUI di shell, bukan lagi dicocokkan manual per View. |
| `domain/contract` | 161 | Reuse+review | Dependency inversion sudah benar. Review: error bertipe (`thiserror`) menggantikan `TransportError(String)`/`RepositoryError(String)`; kontrak streaming dibuat stream async, bukan associated type channel. |
| `domain/service/*` (auth, variable, assertion, tree, encoding, highlight, ntlm, response_tools, runner) | ±4.500 | Reuse | Aturan murni teruji; ini aset terbesar repo. `auth.rs` (1.323) dipecah per skema saat disentuh. |
| `domain/usecase/*` | 483 | Reuse+review | Pola struct+`execute()` dipertahankan; orkestrasi script disatukan ke sini (§8), use case CRUD tipis yang hanya meneruskan repository boleh dilipat ke store/service. |
| `core/repository/*` + `storage.rs` | ±1.800 | Reuse+review | Format YAML + test round-trip dipertahankan. Review: sederhanakan tiga lapis wrapper (method/trait/struct), tulis atomik, error bertipe, hapus jalur JSON lama bila migrasi JSON→YAML sudah tidak dibutuhkan (cek D4). |
| `core/transport/*` (engine, websocket, grpc, sse, graphql) | ±3.200 | Reuse+review | Transport teruji terhadap server lokal. Review: permukaan publik hanya contract domain (fungsi bebas `send`/`connect_ws`/… dihapus agar CLI/app tidak bypass), streaming jadi `Stream` async yang bisa dibatalkan. |
| `core/service/scripting` (QuickJS + prelude) | 1.587 | Reuse | Sandbox + batas waktu/memori + test; `runner.rs` menyusut mengikuti §8. |
| `core/service/{oauth2,tls,net,logging,watch}` | ±1.900 | Reuse+review | Dipakai jalur hidup (proxy/CA/mTLS/token/watcher). Review seperlunya saat disentuh. |
| `core/service/{ai,git,mock_server,system}` | 1.131 | **Delete** ai/git/mock; Reuse+review system | Sama seperti modelnya: tanpa permukaan UI. `system` (buka browser/folder, cek update) tetap dipakai shell/settings. |
| `pkg/migration/*` → `migration/` | 7.150 | Reuse | Konverter murni di atas model domain, test per format. Hanya pindah path + ikut penyesuaian model bila ada. Fixture `examples/` dipertahankan sebagai korpus test. |
| `pkg/cli` → `cli/` | 2.433 | Rewrite struktur, reuse perilaku | `main.rs` 2.316 baris 0 test dipecah `commands/` per subcommand; parsing argumen jadi fungsi murni teruji; jalur eksekusi lewat container + use case yang sama dengan desktop. Kontrak CLI eksternal tidak berubah. |

### 9.2 Design system (`pkg/ui` → `ui/`)

| Modul | Baris | Keputusan | Alasan |
|---|---:|---|---|
| `theme.rs` (token warna/tipografi) | 616 | Reuse+review | Nilai token hasil ukur Bruno + test kontras adalah aset; buang field alias lama (`bg`/`mantle`/`accent` warisan obsidian) dan mutasi palet per style, ganti konstruksi palet eksplisit per style. |
| `style.rs` (kontrak style + renderer) | 2.597 | Rewrite di atas token sama | Kontrak `ThemeStyle` dipertahankan konsepnya, tetapi renderer per keluarga komponen ditulis sebagai struct komponen (§6); proksi identitas style terselubung (mis. border≥3 = Brutalist) dihapus. |
| `components.rs` (78 fungsi bebas) | 1.840 | **Delete** setelah porting | Lapisan ganda adalah sumber kebingungan; setiap fungsi yang masih dipakai menjadi struct di `component/` atau komponen lokal fungsi pemiliknya. |
| `component.rs` (wrapper struct) | 466 | Reuse+review sebagai benih | Arahnya benar; menjadi pola baku §6, diperluas ke semua komponen bersama. |
| `icons.rs` | 496 | Reuse | Ikon vektor khas + test; render tidak lagi `format!` string per frame (cache path/SVG). |
| `textedit.rs` | 791 | Reuse+review | Logika kursor/seleksi murni + teruji; dibungkus komponen stateful `TextField`/`CodeField`, bukan dipanggil manual tiap View. |
| `variables.rs` (highlight `{{var}}`) | 341 | Reuse | Murni + teruji; dipakai `CodeField` dan response. |

### 9.3 UI aplikasi (`app` + `pkg/feature/*` → modul `app/`)

Semua View lama **di-rewrite**; yang dipakai ulang adalah pengetahuan
yang sudah terverifikasi: token & checklist `UI-STANDARDS.md`, daftar
paritas `PARITY.md`, semantik event, dan fungsi murni yang sudah teruji
(codec editor, operasi tree domain). Menyalin View lama ke struktur baru
hanya akan memindahkan penyakitnya.

| Modul lama | Baris | Keputusan | Tujuan di v2 / catatan |
|---|---:|---|---|
| `app/src/main.rs` + hub re-export | 112 | Rewrite | `main.rs` tipis; hub `pub(crate) use` dan `use crate::*` dihapus. |
| `app/src/di.rs` | 145 | Rewrite | Tipis di atas `core::Container` (§8). |
| `app/src/shell/*` (state/bootstrap/root_render/actions/widgets) | 2.017 | Rewrite | `shell/` baru: layout akar, drawer/overlay host, palette, notifikasi, status/title bar. State per layar pindah ke Model screen masing-masing; dispatch aksi jadi Intent. |
| `app/src/navigation/{screen,route}.rs` | 330 | Reuse+review konsep | `Navigator`/`TabNavigator`/`OverlayHost`/`MODE_TABLE` adalah struct murni yang benar — dipindah, diberi test, digeneralisasi jadi registry Route (§5). Trait `Screen` palsu diganti kontrak §5. |
| `app/src/workbench/*` (documents/tabbar/transport) | 1.208 | Rewrite | `workbench/` + `state/Document`; transport pindah ke `services/` dengan pola Task (§7.2). Idempoten buka-request (origin) dipertahankan perilakunya. |
| `app/src/panels/rail_drawer.rs` | 577 | Rewrite | Drawer host di `shell/`; isi drawer = panel dengan kontrak Screen. |
| `app/src/panels/runner_service.rs` | 220 | Rewrite | Runner = panel + effect ke service; hasil live via stream, bukan polling mpsc. |
| `app/src/overlays/render.rs` | 465 | Rewrite | Overlay adalah screen kecil di `OverlayHost` (palette, menu env, notifikasi, about, changelog). |
| `app/src/settings/*` | 1.189 | Rewrite | `screens/settings/` dengan nested navigator; buffer teks per field menjadi draft Model + `TextField`, simpan = Effect. |
| `app/src/screens/{about,navigation,devtools_service}.rs` | 274 | Rewrite / sebagian Delete | About = overlay; devtools tanpa permukaan = hapus (log tetap lewat `logging` core). |
| `app/src/workspace/{operations,persistence}.rs` | 802 | Rewrite | `state/WorkspaceStore` + `services/persistensi`; format file sama, error tidak ditelan. |
| `feature-collections` | 2.492 | Rewrite | `panels/collections/`; operasi tree murni tetap di `domain::tree`. |
| `feature-editor` (termasuk codec/kv/graphql) | 4.267 | Rewrite; codec/kv Reuse+review | `editor/` dengan draft terstruktur (§7.1); fungsi codec teks & logika KV yang teruji dipindah sebagai fungsi murni, View-nya tidak. |
| `feature-response` | 1.597 | Rewrite | `response/`; cache pretty/highlight dipertahankan konsepnya (hitung sekali per response, bukan per render). |
| `feature-environments` | 799 | Rewrite | `panels/environments/`; validasi murni `build_environment` + testnya dipindah ke model. |
| `feature-cookies` | 463 | Rewrite | `panels/cookies/` di atas store. |
| `feature-history` | 352 | Rewrite | `panels/history/` di atas store. |
| `feature-websocket` | 402 | Rewrite | Sub-screen dokumen; sesi di service transport. |
| `feature-grpc` | 529 | Rewrite | Sub-screen dokumen; transport core dipakai ulang. |
| `feature-runner` | 646 | Rewrite | `panels/runner/` membaca store, bukan salinan collection. |
| `feature-mock`, `feature-git` | 1.596 | **Delete** | Sudah di luar workspace; keputusan D2. |
| `examples/`, `packaging/`, `.github/workflows` | — | Reuse+review | Installer 3 platform + CI dipertahankan; sesuaikan path crate & versi alpha. |

Ringkasan hitungan: dari ±58.900 baris, ±27.000 baris fondasi
(domain/core/migration terpilih) dipakai ulang, ±7.200 baris design
system ditulis ulang di atas token/ikon/text-edit yang sama, ±19.000
baris UI aplikasi + CLI ditulis ulang strukturnya, ±3.700 baris kode
mati dihapus. Test yang menjaga fondasi (mayoritas dari 192) tetap
hijau sepanjang jalan — itulah jaring pengamannya.

## 10. Strategi pengujian

Piramida, dari yang termurah dan terbanyak:

1. **Unit murni (fondasi)** — test domain/core/migration yang ada tetap
   wajib hijau di setiap fase; tidak ada fase yang boleh mengorbankannya.
   Tambahan: test round-trip YAML untuk setiap model yang disentuh,
   fixture korpus import (Postman/Bruno/OpenAPI/Insomnia/WSDL/cURL)
   di `examples/` + file rusak/parsial (import tidak boleh gagal total
   karena satu file).
2. **Unit Model screen** — setiap `model.rs` punya test transisi:
   intent masuk → state + effect yang diharapkan. Ini pengganti test
   View yang tidak pernah ada di v1; targetnya semua logika layar
   tercakup tanpa membuka window.
3. **Test komponen & screen dengan GPUI test context** — render komponen
   bersama dan screen utama di `TestAppContext` (verifikasi ketersediaan
   API test di gpui 0.3 pada Fase 2; bila terbatas, fallback-nya adalah
   galeri komponen + audit manual, dan keterbatasan itu dicatat apa
   adanya). Yang diuji: aktivasi keyboard, disabled tidak teraktivasi,
   fokus berpindah benar, overlay Esc berurutan.
4. **Integrasi CLI** — jalankan binary CLI terhadap server lokal
   (mock HTTP lokal + `core/examples/grpc_echo_server.rs`): send, run
   collection + env, import/export, ws, sse, grpc, exit code. Kontrak
   CLI v1 adalah test-nya.
5. **Integrasi transport** — HTTP/WS/SSE/gRPC terhadap server lokal di
   test core; proxy/TLS/mTLS dengan fixture sertifikat lokal.
6. **Gate visual** — `UI-STANDARDS.md` tetap publish gate: checklist
   token/state/permukaan harus PASS atau tercatat batas platform;
   galeri komponen (screen katalog di build debug) untuk memeriksa
   semua komponen × semua style × semua state dalam satu layar;
   tangkapan layar per permukaan sebelum alpha dinyatakan layak,
   diverifikasi Tuan di mesin sendiri (VM headless tidak bisa
   mengklaim PASS visual).
7. **Paritas** — `PARITY.md` menjadi checklist migrasi: setiap baris
   fungsi v1 ditandai *sudah di v2 / sengaja dibuang (D2) / batas
   platform*. Alpha tidak dirilis dengan baris yang belum jelas statusnya.
8. **Kinerja sebagai budget, bukan perasaan** — startup dingin,
   buka collection besar (fixture 10 ribu request), response body besar
   (highlight/virtualisasi tidak mengunci UI), frame time saat scroll
   tree/editor. Diukur di mesin Tuan; angka dicatat di
   `docs/PERFORMANCE.md`.
9. **CI gate tiap fase:** `cargo fmt --check`, `cargo clippy -- -D warnings`,
   `cargo test` workspace, build 3 platform. Tidak ada fase selesai
   dengan gate merah.

## 11. Rencana migrasi (menghapus UI lama)

Prinsip: **tidak ada masa dua UI hidup berdampingan.** Fondasi dibersihkan
dulu selagi CLI membuktikan ia tetap jalan; lalu UI lama dihapus dalam
satu langkah setelah kerangka baru bisa compile; permukaan dibangun satu
per satu di atas kontrak baru. Setiap fase berakhir dengan gate §10.9
hijau dan commit yang bisa dirilis sebagai alpha.

| Fase | Isi | Keluar (exit criteria) |
|---|---|---|
| 0. Bekukan v1 | Tag `v1.4.0` terakhir; salin data contoh v1 sebagai fixture kompatibilitas; setujui keputusan §12. | Tag ada; fixture data v1 di repo; D1–D5 diputuskan. |
| 1. Fondasi bersih | Pecah `models.rs`; error bertipe di contract; hapus alias kompatibilitas; hapus ai/git/mock (domain+core+feature); satukan orkestrasi script ke use case; `core::Container`; pindah `pkg/migration`→`migration/`, `pkg/cli`→`cli/` + pecah commands. UI lama **belum disentuh** dan mungkin tidak compile di akhir fase ini — itu diterima, CLI adalah buktinya. | `cargo test` domain/core/migration/cli hijau; CLI lulus integrasi §10.4; versi workspace `2.0.0-alpha.1`. |
| 2. Design system baru | `ui/` baru: token (nilai sama), kontrak `ThemeStyle`, komponen struct, `TextField`/`CodeField`, ikon, galeri komponen debug. `pkg/ui` lama dihapus di fase ini. | Galeri menampilkan semua komponen × style × state; checklist token/state `UI-STANDARDS.md` PASS di galeri; test komponen hijau. |
| 3. Kerangka app + hapus UI lama | `app/` baru: main tipis, shell, navigation+registry, `WorkspaceStore`/`Document`, services (persistensi, watcher, import/export). **Hapus `pkg/feature/*` dan isi `app/src` lama dalam commit yang sama** begitu kerangka compile. Panel collections + environments + history + cookies di atas store. | Aplikasi membuka data v1, drawer berfungsi, tab dokumen kosong bisa dibuka/ditutup; tidak ada sisa `pkg/`; gate hijau. |
| 4. Workbench | Editor draft terstruktur (semua sub-tab Bruno + Assert + Vars), response (pretty/raw/headers/tests/timeline/examples), kirim HTTP/GraphQL + script + assertions lewat use case bersama. | Paritas kirim-terima v1 untuk HTTP/GraphQL; test model editor/response; round-trip draft tanpa kehilangan field (test). |
| 5. Streaming & runner | WebSocket, SSE, gRPC sebagai sub-screen dokumen; panel runner hasil live; semua lewat pola Task §7.2. | Sesi bisa connect/kirim/stop/tutup tab tanpa bocor; runner paritas CLI. |
| 6. Settings & overlay | Settings nested navigator (umum/tampilan/pintasan/proxy/sertifikat/cache/tentang), palette, notifikasi, menu env/overflow, deep link, restore sesi. | Semua overlay Esc/fokus benar; deep link v1 tetap bekerja; restore sesi membuka tab yang sama. |
| 7. Paritas & alpha | Audit `PARITY.md` + `UI-STANDARDS.md` baris demi baris; budget kinerja §10.8; packaging 3 platform; changelog. | Tidak ada baris paritas berstatus tidak jelas; installer alpha terbit `2.0.0-alpha.N`; tangkapan layar diverifikasi Tuan. |

Aturan selama migrasi:

- **Hapus saat mengganti.** File lama yang fungsinya sudah digantikan
  dihapus di commit yang sama; tidak ada folder `old/`/`legacy/`.
- **Data pengguna tidak pernah jadi korban fase.** Setiap fase yang
  menyentuh persistensi wajib lulus test fixture data v1 (Fase 0).
- **Alpha jujur:** selama Fase 3–6 aplikasi belum paritas; itu dinyatakan
  di changelog alpha, bukan disembunyikan. v1.4.0 tetap rilis stabil
  terakhir sampai alpha dinyatakan layak oleh gate Fase 7.
- Bila sebuah permukaan ternyata tidak dibutuhkan, ia masuk daftar
  *sengaja dibuang* di `PARITY.md` dengan alasan — bukan diam-diam hilang.

## 12. Keputusan yang perlu persetujuan Tuan

| # | Keputusan | Rekomendasi |
|---|---|---|
| D1 | Feature menjadi modul di crate `app` (6 crate), bukan crate per feature. | **Setuju** — akar penyakit `pub`/salinan tema ada di batas crate (§4). |
| D2 | AI, Git Studio, Mock Server dihapus permanen dari v2 (model+service+feature), bisa diambil lagi dari tag v1.4.0 bila kelak diinginkan. | **Hapus** — sudah tanpa UI sejak v1.3.0; menyimpannya berarti menjaga kode mati. |
| D3 | Style tema: kontrak 6 style dipertahankan, tetapi alpha pertama hanya menjamin Material3 (gelap ala Bruno + terang satu bahasa komponen); Glass/Brutalist/Soft/Terminal menyusul setelah paritas, di atas kontrak yang sama. | **Setuju** — paritas fungsi dulu; kontrak menjamin style lain tidak perlu mengubah screen. |
| D4 | Jalur migrasi JSON lama (repository JSON, settings/history JSON) dihapus bila data Tuan sudah YAML semua. | **Hapus setelah cek** folder data Tuan; import JSON Postman/Insomnia tetap (itu format orang lain). |
| D5 | Editor draft terstruktur menggantikan 25-string; mode bulk-edit teks tetap ada sebagai codec. | **Setuju** — menghilangkan kelas bug kehilangan field (§7.1). |

## 13. Risiko & mitigasi

- **Batas GPUI 0.3** (scrollbar tidak bisa distyling, IME, test context,
  title bar kustom per OS): dicatat sebagai batas platform di gate,
  bukan diakali dengan hack rapuh; verifikasi API test & text input
  dilakukan di Fase 2 sebelum kontrak komponen dikunci.
- **Scope creep paritas:** daftar paritas dibekukan di Fase 0 dari
  `PARITY.md`; fitur baru masuk setelah alpha paritas, bukan di tengah.
- **Kehilangan field draft editor:** test round-trip `ApiRequest`
  → draft → `ApiRequest` untuk semua varian body/auth adalah syarat
  Fase 4, memakai fixture collection nyata.
- **Regresi fondasi saat pembersihan Fase 1:** test yang ada adalah
  gate; perubahan model/contract dilakukan satu per satu dengan test
  hijau di antaranya, bukan big-bang.
- **Compile time crate `app`:** dipantau; bila mengganggu, modul stabil
  diangkat jadi crate tanpa mengubah kontrak (§4).
