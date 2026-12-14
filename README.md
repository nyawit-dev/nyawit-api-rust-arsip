# Nyawit API (Rust)

Penguji API local-first seperti Postman, ditulis ulang penuh dengan Rust.
Antarmuka desktop memakai **GPUI**, framework UI-nya editor Zed.
Proyek ini sekaligus kendaraan belajar Rust: komentar di titik-titik
penting ditulis dalam Bahasa Indonesia.

![Jendela utama Nyawit API](docs/screenshots/main-window.png)

![Editor POST dengan body JSON](docs/screenshots/editor-post.png)

*Pratinjau tampilan style Material 3 (mockup PIL dari token desain
pkg/ui — bukan tangkapan layar asli, jendela GPUI asli perlu
desktop). Tema adalah sistem style komponen seperti launcher-tv —
6 style, tiap style bahasa komponennya sendiri, diganti live di
Settings dan tersimpan di settings.yaml.*

| Material 3 | Glass | Brutalist |
|---|---|---|
| ![Material 3](docs/screenshots/style-material3.png) | ![Glass](docs/screenshots/style-glass.png) | ![Brutalist](docs/screenshots/style-brutalist.png) |
| **Soft** | **Terminal** | **Minimal Light** |
| ![Soft](docs/screenshots/style-soft.png) | ![Terminal](docs/screenshots/style-terminal.png) | ![Minimal Light](docs/screenshots/style-minimal-light.png) |

**Dokumentasi:** [Panduan pengguna](docs/USER-GUIDE.md) ·
[Paritas fitur vs aplikasi asli](docs/PARITY.md) ·
[Scripting `bru.*`](docs/SCRIPTING.md) ·
[Katalog komponen & style](docs/COMPONENTS.md) ·
[Performa](docs/PERFORMANCE.md) ·
[Laporan loop pembangunan](docs/LOOP-REPORT.md) ·
[Kontribusi](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

**v1.0.0 — paritas lengkap:** 47 dari 52 baris paritas ✅; 4 🟡
karena batas platform GPUI/keputusan pengguna yang terdokumentasi
(webview tertanam, merge Git interaktif, 22 tema warna → 6 style);
1 ⛔ keputusan pengguna (.bru hanya sumber import, format simpan
YAML). Rinciannya di [docs/PARITY.md](docs/PARITY.md).

## Struktur modul

```
nyawit-api-rust/
├── app/                  Shell GPUI + src/di.rs (composition root / DI)
├── domain/               Domain murni, pola Kotlin (lihat di bawah)
│   └── src/
│       ├── model/        data class: models, cookies, websocket, sse, graphql, grpc, scripting
│       ├── contract/     interface (trait): transport + repository + ScriptEngine
│       ├── service/      AuthService, VariableService, AssertionService, ...
│       └── usecase/      SendRequestUseCase, RunCollectionUseCase, Manage*UseCase, ...
├── core/                 Infrastruktur: implementasi contract domain
│   └── src/
│       ├── repository/   Yaml*Repository di atas file YAML lokal
│       ├── transport/    ReqwestHttpTransport, TungsteniteWebSocketTransport,
│       │                 TonicGrpcTransport, ReqwestSseTransport
│       └── service/      token OAuth2, TLS (proxy/CA/mTLS), logging, scripting bru.* (QuickJS)
└── pkg/
    ├── ui/               Token M3 + ikon vektor + komponen generik
    ├── migration/        Konverter format: Postman/Bruno/OpenAPI/Insomnia/WSDL/cURL/YAML + codegen
    ├── cli/              CLI terminal + src/di.rs (composition root / DI)
    └── feature/
        ├── collections/  Fitur sidebar collection + auth collection
        ├── editor/       Fitur editor request (+ ui-nya sendiri)
        ├── response/     Fitur panel response (+ ui-nya sendiri)
        ├── history/      Fitur riwayat request
        ├── environments/ Fitur environment variabel
        ├── cookies/      Fitur cookie jar per domain
        ├── websocket/    Fitur panel WebSocket
        ├── grpc/         Fitur panel gRPC
        ├── runner/       Fitur runner collection (pilih/urut/tag/data file)
        ├── mock/         Fitur mock server (dashboard/editor route/log)
        └── git/          Fitur Git Studio (status/stage/commit/branch/stash/diff)
```

## Arsitektur: pola Kotlin -> Rust

Proyek ini memakai pola yang sama seperti repo Kotlin pengguna —
DI, interface, use case, contract, service, repository — diterjemahkan
ke idiom Rust (tanpa container DI runtime/reflection):

| Pola Kotlin (Hilt/Koin) | Rust di sini | Di mana |
|---|---|---|
| `interface CollectionRepository` | `trait CollectionRepository` | `domain/src/contract/` |
| `class YamlCollectionRepository : CollectionRepository` | `struct YamlCollectionRepository` + `impl CollectionRepository for ...` | `core/src/repository/` |
| `interface HttpTransport` / implementasi OkHttp | `trait HttpTransport` / `ReqwestHttpTransport` (juga `TungsteniteWebSocketTransport`, `TonicGrpcTransport`, `ReqwestSseTransport`) | `domain/src/contract/`, `core/src/transport/` |
| `class SendRequestUseCase @Inject constructor(transport)` | `struct SendRequestUseCase<T: HttpTransport>` + `SendRequestUseCase::new(transport)` | `domain/src/usecase/` |
| `suspend operator fun invoke()` | `async fn execute()` | `domain/src/usecase/` |
| `class AuthService` (aturan murni) | `struct AuthService` / `VariableService` / `AssertionService` (unit struct, tanpa state) | `domain/src/service/` |
| `data class` / `sealed class` | `struct` / `enum` dengan data | `domain/src/model/` |
| `@Binds` / modul Koin `single { ... }` | wiring eksplisit di `AppContainer::new()` | `app/src/di.rs`, `pkg/cli/src/di.rs` |
| `@Singleton` | satu `AppContainer` dibuat sekali; clone-nya murah (handle folder + unit struct) | `app/src/di.rs`, `pkg/cli/src/di.rs` |
| Constructor injection `@Inject` | parameter `new()`; tipe konkret diisi ke parameter generik use case | composition root |

Bedanya dengan Hilt/Koin: binding interface->implementasi bukan
registrasi runtime, melainkan tipe konkret yang diisi compiler —
wiring salah berarti error compile, bukan crash runtime. Hanya
composition root (`di.rs`) yang tahu pasangan contract->implementasi;
feature/UI/CLI menerima use case yang sudah jadi.

```
app (di.rs) ─┐
             ├─> use case (domain/usecase) ─> contract (domain/contract)
pkg/cli ─────┘        │                              ▲
                      └─> service (domain/service)   │ impl
                      └─> model (domain/model)       │
core/repository (Yaml*Repository) ───────────────────┤
core/transport (Reqwest/Tungstenite/Tonic) ──────────┘
app -> pkg/feature/* -> pkg/ui + domain
app/cli/core -> pkg/migration -> domain (model saja)
domain -> (tidak ada modul internal, tanpa reqwest/tokio/GPUI)
pkg/ui -> (tidak ada modul internal)
```

Alias jalur lama (`domain::models`, `domain::auth`, `domain::ports`,
`domain::usecases`, `nyawit_core::grpc`, `HttpEngine`, ...) tetap ada
sebagai re-export agar feature tidak berubah; struktur internal yang
sebenarnya adalah layout di atas.

| Modul | Isi | Konsep Rust yang dipelajari |
|---|---|---|
| `domain/` | `model/` (Request/Response/Collection/Environment, model WS/SSE, skema GraphQL, parser .proto), `contract/` (trait transport + repository), `service/` (signing auth, substitusi `{{variabel}}`, assertion, encoding), `usecase/` (struct + `execute()`). Tanpa reqwest/tokio/GPUI | struct/enum, ownership & borrowing, trait sebagai interface, generics untuk DI, serde, unit test |
| `core/` (paket `nyawit-core`) | Implementasi contract domain: `repository/` Yaml*Repository file YAML lokal, `transport/` HTTP reqwest + WebSocket tokio-tungstenite + SSE + GraphQL introspection + gRPC tonic/protox/prost-reflect, `service/` token OAuth2 + TLS proxy/CA/mTLS + logging | async/await, `Result` + `?`, implementasi trait crate lain, associated type |
| `pkg/ui/` | Sistem style komponen (kontrak `ThemeStyle`, registry 6 style: Material3/Glass/Brutalist/Soft/Terminal/MinimalLight), token warna+struktural per style, ikon vektor SVG (33), komponen bersama berikon yang men-dispatch ke style aktif — katalog di docs/COMPONENTS.md | memisahkan desain bersama dari fitur |
| `pkg/feature/collections/` | Sidebar pohon collection, badge method, item tree — UI-nya sendiri di `src/ui.rs` | entity GPUI, `EventEmitter` |
| `pkg/feature/editor/` | Editor jenis request (HTTP/GraphQL/WebSocket/gRPC), method/URL/headers/auth/body, GraphQL docs explorer + visual builder — UI-nya sendiri di `src/ui.rs` | state + `cx.notify()`, keyboard, focus |
| `pkg/feature/response/` | Viewer response mono + log streaming SSE — UI-nya sendiri di `src/ui.rs` | render dari state |
| `pkg/feature/websocket/` | Panel WebSocket connect/kirim/ping/log — UI-nya sendiri di `src/ui.rs` | render dari state |
| `pkg/feature/grpc/` | Panel gRPC proto/reflection, daftar method, data JSON, metadata, hasil — UI-nya sendiri di `src/ui.rs` | render dari state |
| `pkg/migration/` | Konverter format saja: import Postman/Bruno (`.bru` sumber import)/OpenAPI 3/Swagger 2/Insomnia/WSDL/cURL/OpenCollection/ZIP, YAML milik sendiri, export Postman/YAML/OpenAPI/OpenCollection/HTML docs/ZIP, codegen curl/httpie/JS/Python/Go/Rust; use case import/export. Hanya bergantung model domain | parser teks, serde_yaml/serde_json, deteksi format, ZIP stored/deflate |
| `pkg/cli/` | Kirim request / jalankan collection dari terminal, cocok untuk CI; `src/di.rs` composition root-nya | parsing argumen, `ExitCode`, `#[tokio::main]`, DI manual |
| `app/` | Shell: merakit fitur, menghubungkan event, status bar (`src/ui.rs`); `src/di.rs` composition root-nya | composition root, background executor, DI manual |

### UI ala Voyager (Compose Multiplatform) -> Rust/GPUI

Komponen dan layar dibungkus "class" seperti Voyager; di Rust
padanannya struct + trait impl + Entity GPUI:

| Voyager (Kotlin) | Rust di sini | Di mana |
|---|---|---|
| `class HomeScreen : Screen` | `struct HomeScreen` + `impl Screen` | `app/src/screen.rs` |
| `ScreenModel` | associated type `Model` (state per layar, mis. `AiState`) | `app/src/state.rs` |
| intent/event UI | associated type `Intent` + dispatch satu pintu (mis. `AiIntent`) | `app/src/screen.rs`, `app/src/ai.rs` |
| `Navigator` (push/pop) | `Navigator<T>` stack; Alt+Kiri = pop | `app/src/screen.rs` |
| `TabNavigator` | `TabNavigator<Tab>` workbench dokumen | `app/src/screen.rs` |
| dialog host | `OverlayHost<T>` tumpukan overlay, Esc tutup teratas | `app/src/screen.rs` |
| lifecycle `onDispose` dll | `on_enter/on_exit/on_dispose` pada trait `Screen` | `app/src/screen.rs` |
| `@Composable fun Content()` | `fn render(&self, shell, cx) -> Div` | trait `Screen` |
| komponen class + props | struct builder `Button::new(..).icon(..).disabled(..).render(&theme)` | `pkg/ui/src/component.rs` |
| registry screen | `MODE_TABLE` mode->(surface,panel) + `page_screen(route)` | `app/src/route.rs` |

Setiap halaman (Home/Mock/Git/Specs/AI/Devtools + seksi Settings)
adalah satu struct `Screen` terdaftar; menambah halaman = satu
baris registry + satu struct Screen + satu render fn.

### Aturan UI

**UI tinggal di feature; `pkg/ui` hanya yang dipakai bersama.**
Setiap feature memiliki `src/ui.rs` sendiri untuk komponen khasnya
(item tree collection, dropdown method, tab editor, viewer response).
`pkg/ui` hanya berisi token M3, ikon, dan primitif yang benar-benar
generik (tombol berikon, chip, kartu, text field, tab, switch). Komponen baru masuk `pkg/ui` hanya kalau
dipakai semua fitur; kalau hanya satu fitur, tinggal di fitur itu.

Data tersimpan lokal di `~/.nyawit-api/` sebagai **YAML** (keputusan
pengguna 2026-12-14): collection `collections/<nama>.nyawit.yaml`,
environment `environments/<nama>.nyawit-env.yaml`, data aplikasi
`settings.yaml`, `history.yaml`, `cookies.yaml`, `oauth2-tokens.yaml`.
Folder bisa diganti lewat env `NYAWIT_API_HOME`. File JSON lama
(`collections/<nama>.json`, `settings.json`, dst) tetap dibaca dan
dimigrasi otomatis ke YAML saat dimuat/disimpan, lalu file JSON-nya
dihapus. Format `.bru` Bruno **bukan** format simpan kita — folder
Bruno hanya sumber import, hasilnya disimpan sebagai YAML.

## Fitur

- Method GET/POST/PUT/PATCH/DELETE/HEAD/OPTIONS, header bebas
- **Jenis request** HTTP/GraphQL/WebSocket/gRPC per tab; panel
  bawah mengikuti jenisnya (response, log WebSocket, panel gRPC)
- Tab editor lengkap: **Params** (tersinkron ke URL), Headers,
  **Auth** lengkap (Inherit dari collection, Bearer, Basic, API Key
  header/query, Digest, OAuth 1.0, OAuth 2.0 semua grant + refresh
  + token store, AWS SigV4, WSSE, Akamai EdgeGrid, NTLMv2), **Body**
  (JSON + indikator validasi, raw, form URL-encoded,
  multipart termasuk upload file, GraphQL, XML, SOAP dengan
  header SOAPAction otomatis), **GraphQL Docs** (introspection,
  cari tipe/field, dokumentasi per tipe, visual builder field
  root yang menggenerate query)
- **WebSocket** ws/wss: headers handshake + auth subset,
  connect/kirim teks/ping/close, log pesan berwarna; proxy
  (manual/system/PAC + bypass), CA kustom, dan mTLS per host
  dari Settings/collection ikut dipakai (juga untuk gRPC)
- **SSE**: stream text/event-stream ke log panel response
  (Mulai/Berhenti), parser event/id/data/retry
- **gRPC dinamis tanpa protoc**: file .proto dikompilasi protox,
  pesan JSON<->protobuf prost-reflect, transport tonic;
  unary + server/client/bidi-streaming, metadata, server
  reflection v1/v1alpha, daftar method bisa diklik
- **Tab request banyak** sekaligus, indikator perubahan (●),
  **command palette Ctrl+K** (cari aksi/request/collection/
  environment/settings), shortcut lengkap + **keybinding
  kustom** (Ctrl+Enter kirim, Ctrl+S/Shift+S simpan,
  Ctrl+T/Shift+T/N/W/Shift+W tab, Ctrl+1-9, Ctrl+F cari
  sidebar, Ctrl+O import, Ctrl+E environment, Ctrl+,
  preferences, Ctrl+=/-/0 zoom, Ctrl+` terminal, Ctrl+Q
  keluar, Alt+Shift+F prettify)
- **Environments**: buat/edit variabel, pilih yang aktif,
  substitusi `{{baseUrl}}`, `{{token}}`, dst. di URL/header/
  params/auth/body
- **History**: daftar riwayat, klik untuk memuat ulang, bersihkan
- **Import/export + migrasi format** (`pkg/migration`, auto-detect):
  import Postman Collection v2.1 + environment, folder Bruno
  (`bruno.json` + `.bru` + `environments/*.bru`, sumber import saja),
  OpenAPI 3/Swagger 2 (JSON/YAML), Insomnia v4 JSON + v5 YAML,
  WSDL (request SOAP),
  paste cURL, dan YAML kita sendiri; export Postman/YAML/OpenAPI;
  codegen snippet curl/HTTPie/JS fetch/Python requests/Go/Rust
  reqwest, **OpenCollection + ZIP** import/export, **HTML docs**
  satu file. GUI: field import di sidebar menerima path file/folder
  format apa pun, tombol **Export YAML** per collection menulis
  `exports/<nama>.nyawit.yaml` di folder data; export
  HTML/ZIP/OpenCollection lewat command palette
- **Collections pohon bersarang**: folder `a/b/c`
  expand/collapse, CRUD + clone + copy/paste collection/folder/
  request, geser naik/turun + pindah folder, pencarian sidebar,
  filter tag, settings collection/folder (auth/headers/vars/
  script/tests/docs Markdown), docs/tags/examples per request,
  settings per-request (timeout/redirect/auth-redirect/encoding).
  File collection yang berubah di disk auto-refresh (`notify`),
  `.env` folder data dimuat sebagai variabel global + editor
  .env GUI (rail Env, komentar dipertahankan), tab
  di-restore dari `session.yaml` (+ reopen closed, save all,
  recent collections)
- **Runner** GUI + CLI: pilih/urutan request, delay, tag
  include/exclude, folder, bail, tests-only, data file CSV/JSON
  per iterasi, konfigurasi tersimpan, hasil live + timeline,
  stop; CLI reporter `json|junit|html`
- Response lengkap: header status/waktu/ukuran, mode
  Pretty/Raw/Preview HTML-teks/Hex/Base64, cari di body, copy,
  download, bookmark, examples, layout vertikal/horizontal,
  timeline per tab, kartu error, batas render 2000 baris;
  syntax highlighting JSON custom
- Editor Params/Headers mode tabel + bulk-edit, body SPARQL +
  Binary, prettify JSON/XML, data-type selector, tab Docs +
  Settings per request
- **Auth collection/folder** di sidebar (panel Settings per
  collection/folder); request ber-auth Inherit memakainya
  (folder terdalam menang), termasuk di CLI `run`
- **Cookie jar**: cookie response disimpan dan dikirim otomatis per
  domain/path, CRUD di sidebar dan CLI `cookies`
- **Mock server (beta)**: route dari response examples
  collection atau operasi OpenAPI, matcher
  method/path/header/query/body, delay, dashboard + editor
  route + log di rail Mock, CLI `mock serve`
- **Multi-workspace**: registry `workspaces.yaml`, folder per
  workspace, switcher + home overview Markdown + variabel
  workspace, pindah collection antar workspace, environment
  global vs workspace, CLI `--workspace`
- **Collection settings Lanjutan**: presets request, protobuf
  proto paths, proxy/certs/CA per collection, sumber OpenAPI,
  Collection App HTML/JS (preview + browser sistem)
- **OpenAPI sync + API specs**: cek diff endpoint, sinkron
  dari URL/file, viewer endpoint (rail Specs, CLI `openapi`)
- **Git Studio** via git CLI: status/stage/commit/branch/
  pull/push (token env)/stash/log/diff/konflik/clone
  (rail Git, CLI `git`)
- **Asisten AI** OpenAI-compatible: chat, generate script,
  inline explain/fix, autocomplete model, API key masked
  (rail AI, Preferences > AI, CLI `ai`)
- **Preferences** per seksi General/Display/Keybindings/Proxy/
  Certs/AI/Beta/Cache/About-Golden: timeout, redirect, TLS,
  proxy manual/system/PAC (`FindProxyForURL` subset: file .pac
  lokal / URL http), CA/mTLS, cookie, auto-save + delay,
  font/zoom menskala semua teks (faktor skala tema), splitter
  sidebar + panel response bisa di-drag dan persisten, tooltip
  icon button, empty/loading/error state + coba lagi, pemilih
  file native OS (import/upload/.proto/sertifikat), editor
  berkursor + seleksi + clipboard (Ctrl+A/C/X/V, Home/End,
  panah, Shift+Tab), Esc menutup dialog, F6 siklus fokus panel,
  keybinding kustom, toggle beta, bersihkan cache; onboarding
  pertama, notifikasi, changelog viewer, terminal
  terintegrasi, monitor CPU/RAM proses, devtools console +
  panel performa, cek pembaruan GitHub (notifikasi saja)
- Collection tersimpan sebagai YAML local-first (`*.nyawit.yaml`), assertion
  status/body/JSON path, waktu respons dan ukuran
- **Scripting `bru.*`** (QuickJS, sandbox safe/developer):
  pre-request/post-response/tests script per request dengan
  warisan collection/folder, `test`/`expect` subset chai,
  assertion no-code, scope variabel runtime>folder>collection>
  environment>workspace>global>dynamic (`{{$randomUUID}}` dst), prompt
  variable `{{?nama}}`, secret dimask, `bru.sendRequest`/
  `runRequest`/`setNextRequest`/`skipRequest`/`visualize`,
  cookie jar + token OAuth2 dari script, library lokal
  `bru.requireLocal`/`importLocal` (mode developer, CommonJS
  mini + cache), test async + top-level await + setTimeout,
  translasi `pm.*`
  Postman saat import. Tab editor Script/Tests/Assertions,
  tab response Tests/Preview. Detail: docs/SCRIPTING.md,
  contoh: examples/scripting-collection.json

## Format file & migrasi

| Data | File kita (YAML) | Baca-mundur |
|---|---|---|
| Collection | `collections/<nama>.nyawit.yaml` | `collections/<nama>.json` lama -> dimigrasi ke YAML |
| Environment | `environments/<nama>.nyawit-env.yaml` | `environments/<nama>.json` lama -> dimigrasi |
| Settings/history/cookies/token OAuth2 | `settings.yaml`, `history.yaml`, `cookies.yaml`, `oauth2-tokens.yaml` | `*.json` lama -> dimigrasi |
| Workspace | `workspaces.yaml` + `workspaces/<slug>/{collections,environments}/` (bawaan di folder data) | data lama = workspace Utama |

Import (auto-detect dari isi file/folder, GUI + CLI `import`):
Postman collection/environment, folder Bruno (`bruno.json`,
`collection.bru`, `folder.bru`, request `.bru`,
`environments/*.bru` — **sumber import saja**, bukan format
simpan), OpenAPI 3/Swagger 2, Insomnia export v4 JSON/v5 YAML, WSDL (SOAP),
teks cURL, OpenCollection, ZIP, dan YAML kita. Export:
`--format postman|yaml|openapi|opencollection|html|zip`.
Mock tersimpan di `mocks.yaml`.
Contoh: `examples/collection.nyawit.yaml`,
`examples/environment.nyawit-env.yaml`, `examples/bruno-collection/`.

## Menjalankan CLI

```bash
cargo run -p cli -- send GET https://httpbin.org/get --assert-status 200
cargo run -p cli -- send POST https://httpbin.org/post --body '{"a":1}' --bearer TOKEN
cargo run -p cli -- send POST https://a.b/login --form email=a@b.id --form password=x
cargo run -p cli -- send POST https://a.b/upload --multipart berkas=@foto.png
cargo run -p cli -- send POST https://a.b/graphql --graphql '{ me { id } }'
cargo run -p cli -- run examples/collection.nyawit.yaml --env examples/environment.nyawit-env.yaml
cargo run -p cli -- run examples/scripting-collection.json --env examples/environment.json --prompt id=42
cargo run -p cli -- run collection.nyawit.yaml --tags smoke --exclude-tags lambat --delay 100 --bail --data data.csv --reporter junit --reporter-output laporan.xml
cargo run -p cli -- send POST https://a.b/sparql --sparql 'SELECT * WHERE {}'
cargo run -p cli -- send POST https://a.b/upload --binary berkas.bin --content-type application/octet-stream
cargo run -p cli -- import postman.json --save
cargo run -p cli -- import examples/bruno-collection --save
cargo run -p cli -- import --curl "curl https://httpbin.org/get" --save
cargo run -p cli -- export examples/collection.nyawit.yaml --format yaml|postman|openapi|opencollection|html|zip [keluaran]
cargo run -p cli -- mock serve examples/mock-collection.nyawit.yaml --port 4010
cargo run -p cli -- mock serve openapi.yaml --port 4010
cargo run -p cli -- docs generate examples/collection.nyawit.yaml docs.html
docker build -t nyawit-api-cli . && docker run --rm -p 4010:4010 -v "$PWD:/work" nyawit-api-cli mock serve /work/examples/mock-collection.nyawit.yaml --port 4010 --host 0.0.0.0
cargo run -p cli -- codegen curl|httpie|js|python|go|rust examples/collection.nyawit.yaml
cargo run -p cli -- history
cargo run -p cli -- send GET https://a.b/terproteksi --digest user:pass
cargo run -p cli -- send GET https://a.b/data --oauth2-grant client_credentials --oauth2-token-url https://idp/token --oauth2-client-id ID --oauth2-client-secret SECRET
cargo run -p cli -- oauth2 authorize-url --grant authorization_code --auth-url https://idp/authorize --client-id ID --redirect-uri http://localhost:8765/cb
cargo run -p cli -- send GET https://a.b/ --proxy http://proxy:8080 --proxy-bypass localhost,*.internal --ca ca.pem --client-cert a.b=klien.p12 --client-cert-pass SECRET
cargo run -p cli -- cookies list
cargo run -p cli -- cookies clear example.com
cargo run -p cli -- ws ws://localhost:9000/echo --send halo --header 'X-App: nyawit'
cargo run -p cli -- sse https://a.b/events --max-events 5
cargo run -p cli -- graphql https://a.b/graphql --introspect
cargo run -p cli -- graphql https://a.b/graphql --search user
cargo run -p cli -- grpc --proto examples/echo.proto --list
cargo run -p cli -- grpc --proto examples/echo.proto --method nyawit.echo.v1.EchoService/Echo --data '{"message":"halo","count":1}' http://localhost:50051
cargo run -p cli -- grpc --reflection --list http://localhost:50051
cargo run -p cli -- send POST https://a.b/soap --soap '<soap:Envelope>...</soap:Envelope>' --soap-action urn:Echo
cargo run -p cli -- workspace list
cargo run -p cli -- workspace create "Tim B"
cargo run -p cli -- --workspace "Tim B" import openapi.yaml --save
cargo run -p cli -- workspace move-collection "API Saya" Utama "Tim B"
cargo run -p cli -- openapi spec openapi.yaml
cargo run -p cli -- openapi check collection.nyawit.yaml
cargo run -p cli -- openapi sync collection.nyawit.yaml
cargo run -p cli -- git status --dir .
cargo run -p cli -- git stage --dir . && cargo run -p cli -- git commit "ubah collection" --dir .
NYAWIT_GIT_TOKEN=... cargo run -p cli -- git push --dir .
cargo run -p cli -- ai test --endpoint https://api.openai.com/v1 --model gpt-4o-mini --api-key sk-...
cargo run -p cli -- ai generate-script "simpan token dari response" --endpoint https://api.openai.com/v1 --model gpt-4o-mini
```

Exit code 0 kalau semua assertion lulus, 1 kalau ada yang gagal —
siap dipakai di CI.

## Menjalankan aplikasi GPUI

```bash
cargo run -p app
```

Di jendela: klik tombol **Jenis** untuk mengganti
HTTP/GraphQL/WebSocket/gRPC (panel bawah mengikuti), tombol method
untuk mengganti method, tab editor Params/Headers/Auth/Body/
GraphQL Docs (params satu per baris `kunci=nilai`,
headers `Nama: nilai`, `#` untuk menonaktifkan baris). Jenis auth
dan body diganti dengan klik tombolnya. Tab GraphQL Docs:
Introspection memuat skema, klik field root untuk memilih lalu
"Buat query dari pilihan". Jenis WebSocket menampilkan panel
connect/kirim/log; jenis gRPC menampilkan panel proto/reflection,
daftar method, data JSON, dan metadata. Tombol "SSE: Mulai stream"
di panel response men-stream endpoint request aktif ke log. Shortcut: Ctrl+Enter kirim,
Ctrl+S simpan ke collection "Tersimpan", Ctrl+T tab baru, Ctrl+W
tutup tab. Sidebar berisi Environments (klik untuk aktif, klik lagi
untuk edit variabel), Collections (termasuk import auto-detect
Postman/Bruno/OpenAPI/Insomnia/WSDL/YAML lewat path file/folder,
export YAML per collection, dan auth per collection), Cookies, dan History (klik
untuk memuat ulang). Tombol Settings membuka timeout/redirect/TLS/
cookie/proxy/CA/sertifikat klien. Tab Auth men-cycle semua jenis
auth; untuk OAuth2 authorization-code/implicit, URL otorisasi
ditampilkan untuk dibuka di browser lalu code/token ditempel
kembali ke field-nya.

## Dukungan platform

Aplikasi GPUI dan CLI dibangun untuk tiga platform desktop, dan CI
mem-build release binary di ketiganya pada setiap push:

| Platform | Binary | Renderer GPUI | Prasyarat build |
|---|---|---|---|
| Linux x86_64 | `nyawit-api`, `nyawit-api-cli` | Wayland + X11 (wgpu/Vulkan) | Library sistem di bawah |
| macOS (Apple Silicon) | `nyawit-api`, `nyawit-api-cli` | Metal | Xcode Command Line Tools |
| Windows x86_64 | `nyawit-api.exe`, `nyawit-api-cli.exe` | DirectX (wgpu) | MSVC + Windows SDK (Visual Studio Build Tools) |
| FreeBSD x86_64 | `nyawit-api`, `nyawit-api-cli` | Wayland + X11 (wgpu/Vulkan) | Library sistem seperti Linux, via `pkg` |
| Android (aarch64) | mesin `domain` + `core` saja | — | Android NDK + cargo-ndk |

Catatan jujur per platform:

- **FreeBSD**: lapisan platform GPUI 0.3 resmi mendukung FreeBSD
  (memakai backend yang sama dengan Linux), jadi aplikasi seharusnya
  ter-build dari sumber dengan dependensi `pkg` yang setara. Belum
  diuji di CI karena GitHub Actions tidak menyediakan runner FreeBSD,
  dan binary rilis belum diterbitkan untuk FreeBSD.
- **Android**: GPUI saat ini desktop-only (tidak ada backend
  Android), jadi antarmuka GPUI belum bisa jalan di Android. Yang
  sudah terbukti: mesinnya — `domain` + `core` di-cross-compile ke
  `aarch64-linux-android` di CI pada setiap push. Arsitektur modul
  memang disiapkan untuk ini: shell Android di masa depan cukup
  memakai ulang `domain` + `core` yang sama, tanpa mengubah mesin.

Binary siap pakai untuk ketiganya diterbitkan di GitHub Releases
pada setiap tag `v*`, lengkap dengan checksum SHA-256:

| Platform | Installer | Arsip portabel |
|---|---|---|
| Linux x86_64 | `nyawit-api_<versi>_amd64.deb` | `.tar.gz` |
| macOS Apple Silicon | `nyawit-api-<versi>-macos-arm64.dmg` (bundel `.app`) | `.tar.gz` |
| Windows x86_64 | `nyawit-api-<versi>-windows-x86_64-setup.exe` | `.zip` (berisi `.exe`) |

Installer dibuat workflow rilis dari skrip di `packaging/`
(`linux/make-deb.sh`, `macos/make-dmg.sh`, `windows/nyawit-api.iss`).
Catatan jujur: `.dmg` dan installer Windows belum ditandatangani
(notarization/Authenticode), jadi macOS/Windows mungkin menampilkan
peringatan pengembang tidak dikenal pada pembukaan pertama.

### Build dari sumber

Semua platform butuh Rust stable (rustup). Lalu:

```bash
cargo build -p app -p cli --release
```

Prasyarat per sistem operasi:

- **Linux** (Debian/Ubuntu): library pengembangan grafis GPUI —

  ```bash
  sudo apt-get install -y libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
      libvulkan-dev libfontconfig1-dev libx11-dev libxcb1-dev
  ```

  Di mesin desktop biasa sebagian sudah ada; di server headless
  aplikasi tidak bisa dibuka (tidak ada layar), tapi build tetap jalan.
- **macOS**: `xcode-select --install` (Xcode Command Line Tools
  menyediakan Metal SDK). Tidak ada dependensi tambahan.
- **Windows**: Visual Studio Build Tools dengan workload
  "Desktop development with C++" (MSVC + Windows SDK), target Rust
  `x86_64-pc-windows-msvc` (default rustup di Windows).

Data lokal disimpan di `~/.nyawit-api/` (Linux/macOS) atau
`%USERPROFILE%\.nyawit-api\` (Windows), bisa diubah lewat env
`NYAWIT_API_HOME`.

## Cara menjalankan

### Dari binary rilis (tanpa Rust)

Unduh paket platform Anda dari GitHub Releases, ekstrak, lalu:

```bash
./nyawit-api            # aplikasi desktop (Linux/macOS)
nyawit-api.exe          # aplikasi desktop (Windows)
./nyawit-api-cli send GET https://httpbin.org/get --assert-status 200
```

### Dari sumber

Prasyarat: Rust stable dari [rustup](https://rustup.rs), plus
prasyarat per OS di tabel platform di atas (library grafis Linux,
Xcode Command Line Tools di macOS, MSVC + Windows SDK di Windows).

```bash
git clone https://github.com/nyawit-dev/nyawit-api-rust.git
cd nyawit-api-rust
cargo run -p app                                   # aplikasi GPUI
cargo run -p cli -- send GET https://httpbin.org/get --assert-status 200
cargo run -p cli -- run examples/collection.nyawit.yaml --env examples/environment.nyawit-env.yaml
cargo run -p cli -- history
cargo run -p cli -- send GET https://a.b/terproteksi --digest user:pass
cargo run -p cli -- send GET https://a.b/data --oauth2-grant client_credentials --oauth2-token-url https://idp/token --oauth2-client-id ID --oauth2-client-secret SECRET
cargo run -p cli -- oauth2 authorize-url --grant authorization_code --auth-url https://idp/authorize --client-id ID --redirect-uri http://localhost:8765/cb
cargo run -p cli -- send GET https://a.b/ --proxy http://proxy:8080 --proxy-bypass localhost,*.internal --ca ca.pem --client-cert a.b=klien.p12 --client-cert-pass SECRET
cargo run -p cli -- cookies list
cargo run -p cli -- cookies clear example.com
cargo run -p cli -- ws ws://localhost:9000/echo --send halo --header 'X-App: nyawit'
cargo run -p cli -- sse https://a.b/events --max-events 5
cargo run -p cli -- graphql https://a.b/graphql --introspect
cargo run -p cli -- graphql https://a.b/graphql --search user
cargo run -p cli -- grpc --proto examples/echo.proto --list
cargo run -p cli -- grpc --proto examples/echo.proto --method nyawit.echo.v1.EchoService/Echo --data '{"message":"halo","count":1}' http://localhost:50051
cargo run -p cli -- grpc --reflection --list http://localhost:50051
cargo run -p cli -- send POST https://a.b/soap --soap '<soap:Envelope>...</soap:Envelope>' --soap-action urn:Echo
cargo run -p cli -- workspace list
cargo run -p cli -- workspace create "Tim B"
cargo run -p cli -- --workspace "Tim B" import openapi.yaml --save
cargo run -p cli -- workspace move-collection "API Saya" Utama "Tim B"
cargo run -p cli -- openapi spec openapi.yaml
cargo run -p cli -- openapi check collection.nyawit.yaml
cargo run -p cli -- openapi sync collection.nyawit.yaml
cargo run -p cli -- git status --dir .
cargo run -p cli -- git stage --dir . && cargo run -p cli -- git commit "ubah collection" --dir .
NYAWIT_GIT_TOKEN=... cargo run -p cli -- git push --dir .
cargo run -p cli -- ai test --endpoint https://api.openai.com/v1 --model gpt-4o-mini --api-key sk-...
cargo run -p cli -- ai generate-script "simpan token dari response" --endpoint https://api.openai.com/v1 --model gpt-4o-mini
```

Build release untuk dipakai harian: `cargo build -p app -p cli --release`,
binary-nya di `target/release/nyawit-api` dan `nyawit-api-cli`
(`.exe` di Windows).

### Android

Belum ada aplikasi Android (GPUI desktop-only, lihat catatan
platform). Yang bisa dipakai ulang sekarang adalah mesinnya:
`cargo ndk -t arm64-v8a check -p domain -p nyawit-core` membuktikan
`domain` + `core` ter-compile untuk Android.

## Tes

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Status verifikasi (jujur)

- Tes unit/integrasi workspace (di luar `app`): lihat angka terbaru
  di [docs/LOOP-REPORT.md](docs/LOOP-REPORT.md) putaran final;
  `cargo clippy --workspace --all-targets` pedantic bersih dan
  `cargo check -p app` lulus pada v1.0.0.
- CLI terverifikasi mengirim request sungguhan ke server lokal,
  menjalankan collection + environment + assertion, import/export,
  mock server, dan mencatat riwayat. Angka performa (startup,
  collection 1000 request, history besar, pencarian):
  [docs/PERFORMANCE.md](docs/PERFORMANCE.md).
- `app` + `pkg/feature/*` + `pkg/ui` (GPUI 0.3 + gpui_platform):
  menjalankan jendelanya butuh desktop grafis, jadi tampilan belum
  diverifikasi visual di mesin headless ini; screenshot di atas
  mockup dari token desain, bukan tangkapan asli.
- Standar proyek: rustfmt + clippy pedantic bersih, CI GitHub
  Actions (fmt/clippy/test + build release app/cli di Linux, macOS,
  Windows; rilis binary per platform pada tag `v*`), CONTRIBUTING,
  CHANGELOG semver, error `thiserror`, logging `tracing`
  (`RUST_LOG=debug`), feature flag `socks` di core.

## Roadmap belajar

1. Baca `domain/src/model/models.rs` — ownership dan borrowing.
2. Baca `domain/src/contract/` — trait sebagai kontrak (dependency inversion).
3. Baca `core/src/transport/` — async/await dan error handling.
4. Baca `domain/src/service/` — assertion, variabel, signing auth.
5. Baca `app/src/di.rs` + `pkg/cli/src/di.rs` — composition root / DI manual.
6. Baca `pkg/feature/editor/src/ui.rs` — state, event, dan render GPUI.
7. Baca `pkg/ui/` — kontrak `ThemeStyle` dan 6 style komponen.
8. Baca `pkg/migration/` — parser format Postman/Bruno/OpenAPI.
9. Tantangan: tambah jenis auth baru di `domain` + `core` lengkap
   dengan unit test, tanpa menyentuh feature UI selain tab Auth.
