# Paritas Fitur: nyawit-api (JS asli) vs nyawit-api-rust

Sumber: review 3 AI (inventaris asli di repo nyawit-dev/nyawit-api — rebrand
fork Bruno, Electron+React; inventaris Rust v0.2.0; checklist kelas
Postman/Insomnia/Bruno). Aturan pengguna: UI boleh berbeda, **semua fungsi
asli wajib ada**. Tabel ini checklist loop pembangunan.

Status: ✅ ada · 🟡 sebagian · ❌ belum · ⛔ mustahil/terdokumentasi

**Audit final v1.0.0 (putaran poles B, 2026-12-14):** 52 baris —
47 ✅, 4 🟡, 0 ❌, 1 ⛔. Empat 🟡 semuanya batas platform
GPUI/keputusan pengguna dengan fungsi pengganti yang bekerja
(Collection Apps & OAuth2 tanpa webview tertanam, Git tanpa merge
interaktif/konflik 3-arah, 22 tema warna diganti 6 style komponen);
satu ⛔ keputusan pengguna (.bru hanya sumber import). Tidak ada
baris ❌ tersisa; rincian alasan di akhir dokumen ini.

| Fitur | Asli | Rust | Status |
|---|---|---|---|
| HTTP request semua method | ✅ | ✅ | ✅ |
| GraphQL query+variables | ✅ | ✅ | ✅ |
| GraphQL introspection + docs explorer + visual builder | ✅ | ✅ introspection, cari tipe/field, docs per tipe, builder field root (query/mutation/subscription) | ✅ |
| gRPC (proto, metadata, streaming, reflection) | ✅ | ✅ proto dinamis (protox+prost-reflect, tanpa protoc), metadata, unary + server/client/bidi streaming, reflection v1/v1alpha, proxy/CA/mTLS dari settings (poles A) | ✅ |
| WebSocket connect/send/log | ✅ | ✅ ws/wss, headers + auth subset, kirim teks, ping/pong, log GUI/CLI | ✅ |
| SSE streaming | ✅ | ✅ parser event/id/data/retry, log GUI + CLI `--max-events` | ✅ |
| SOAP via WSDL import | ✅ | ✅ body XML + SOAP + SOAPAction; import WSDL 1.1 (operasi binding, soapAction, skeleton schema) batch 4 | ✅ |
| Paste cURL jadi request | ✅ | ✅ parser cURL (opsi umum, auth/body/form/multipart) CLI `import --curl` + auto-detect teks | ✅ |
| Per-request settings (encoding, redirect auth, max redirect, timeout, tags) | ✅ | ✅ tab Settings editor + CLI send; dipakai mesin (auth dibuang lintas host kecuali follow-auth) | ✅ |
| Docs Markdown request/folder/collection | ✅ | ✅ field docs + render sederhana (heading/list/code/quote) GUI + import Bruno/Postman | ✅ |
| Response examples tersimpan | ✅ | ✅ simpan/bookmark/list/klik muat di panel response, import saved response Postman | ✅ |
| Collection Apps (HTML/JS webview) | ✅ beta | 🟡 field `app_html` per collection, editor+preview teks di settings Lanjutan, buka di browser sistem (file sementara); GPUI tanpa webview tertanam | 🟡 |
| Auth none/basic/bearer/API key | ✅ | ✅ | ✅ |
| Auth inherit collection/folder | ✅ | ✅ collection + folder bersarang (terdalam menang) | ✅ |
| Auth digest | ✅ | ✅ MD5/SHA-256, qop auth/auth-int | ✅ |
| Auth NTLM | ✅ | ✅ NTLMv2 type1/type3 manual (v1 DES tidak) | ✅ |
| Auth OAuth1 | ✅ | ✅ HMAC-SHA1 | ✅ |
| Auth OAuth2 (auth-code/implicit/client-cred/password+refresh, browser, token store) | ✅ | 🟡 semua grant + refresh + token store; auth-code/implicit via browser eksternal + paste code/token (bukan webview tertanam) | 🟡 |
| Auth AWS SigV4 | ✅ | ✅ + session token | ✅ |
| Auth Akamai EdgeGrid (beta) | ✅ | ✅ EG1-HMAC-SHA256 | ✅ |
| Auth WSSE | ✅ | ✅ UsernameToken PasswordDigest | ✅ |
| Client certs mTLS per host + custom CA | ✅ | ✅ PEM/P12 modern+legacy per host, CA bundle | ✅ |
| Proxy manual/PAC/system + bypass | ✅ | ✅ manual http/socks5 + bypass + system env + PAC subset (file/URL http) untuk HTTP/SSE/WS/gRPC (poles A) | ✅ |
| Body multipart/form/JSON/XML/text/SPARQL/binary/none | ✅ | ✅ semua termasuk SPARQL + Binary file (editor/CLI/mesin) | ✅ |
| Prettify JSON/XML, bulk-edit tabel | ✅ | ✅ prettify JSON/XML + tabel/bulk-edit params/headers + data-type selector | ✅ |
| Format .bru sebagai storage | ✅ | ⛔ keputusan pengguna 2026-12-14: .bru hanya sumber import (✅ batch 4), format simpan YAML kita | ⛔ |
| YAML/OpenCollection, folder bersarang, drag-drop, clone/copy/paste | ✅ | ✅ YAML kita + OpenCollection dasar import/export, pohon folder bersarang + CRUD/clone/copy-paste/geser/pindah GUI (drag-drop diganti geser+menu, GPUI) | ✅ |
| Multi-workspace | ✅ | ✅ registry `workspaces.yaml`, folder per workspace `workspaces/<slug>/` (bawaan di folder data lama), switcher+home overview Markdown+variabel workspace, pindah collection antar workspace, env global/workspace, CLI `--workspace` + `workspace list/create/switch/overview/docs/move-collection` | ✅ |
| Collection settings (auth/headers/vars/script/tests/docs/presets/protobuf/proxy/certs) | ✅ | ✅ panel Settings collection+folder + tab Lanjutan: presets request (pakai preset), protobuf proto paths (fallback gRPC), proxy per collection, certs mTLS+CA per collection (menimpa global saat kirim/run), OpenAPI source, Collection App | ✅ |
| File-watching auto-refresh + dotenv watcher | ✅ | ✅ notify: collections/*.yaml auto-refresh + .env folder data dimuat/diawasi | ✅ |
| Snapshot/session restore tab, reopen closed, save all | ✅ | ✅ session.yaml restore tab, reopen closed, save all, recent collections | ✅ |
| Command palette Ctrl+K, sidebar search, tags filter | ✅ | ✅ palette fuzzy aksi/request/collection/env/settings + sidebar search + filter tag | ✅ |
| Share/export ZIP/YAML/Postman, HTML docs | ✅ | ✅ ZIP/OpenCollection/YAML/Postman/OpenAPI/HTML docs (GUI palette + CLI) | ✅ |
| Env per-collection/global/workspace, scope berlapis, secret mask, .env editor, prompt vars, dynamic vars | ✅ | 🟡 scope runtime>folder>collection>environment>workspace>global>dynamic (`bru.getWorkspaceVar`), env scope global (folder data, semua workspace) vs workspace, secret mask, prompt/dynamic vars; .env dimuat+diawasi + editor .env GUI (poles A) | ✅ |
| Scripting pre/post/tests JS `bru.*`, sandbox safe/developer, external libs | ✅ | ✅ QuickJS safe/developer (developer hanya via bru.*), bru.* lengkap, test/expect subset chai, `bru.requireLocal` library lokal + test async/top-level await (poles A) | ✅ |
| Assertions no-code | ✅ | ✅ tab Assertions editor + CLI --assert, warisan folder/collection | ✅ |
| Runner collection/folder (pilih, urut, delay, tags, hasil live, stop) | ✅ | ✅ GUI runner (pilih/urut/delay/tag/folder/bail/tests-only/data file/config tersimpan/live+timeline/stop) + CLI setara | ✅ |
| Response pane pretty/raw/preview HTML/hex/base64, search, copy, download, bookmark, timeline | ✅ | ✅ semua + header status/waktu/ukuran, layout v/h, error card, examples, render cap (preview HTML sebagai teks, GPUI tanpa webview) | ✅ |
| Cookie jar CRUD per domain + script access | ✅ | ✅ CRUD GUI/CLI + otomatis + bru.cookies jar get/set/delete | ✅ |
| Import Bruno/OpenCollection/Postman/Insomnia/OpenAPI3/Swagger2/WSDL/ZIP, OpenAPI sync, API specs viewer | ✅ | ✅ semua import auto-detect + OpenAPI sync (sumber URL/file tersimpan, snapshot endpoint, cek diff +/−/~, sinkron mempertahankan settings collection) + API specs viewer GUI (rail Specs) + CLI `openapi spec/check/sync` | ✅ |
| Export Postman/OpenCollection/OpenAPI/env/HTML docs | ✅ | ✅ Postman/YAML/OpenAPI/OpenCollection/HTML docs/ZIP/env (YAML+Postman) | ✅ |
| Code generation snippet (curl dll) | ✅ | ✅ curl/httpie/JS fetch/Python requests/Go/Rust reqwest (CLI `codegen`) | ✅ |
| Mock server beta (examples/OpenAPI, matcher, log) | ✅ | ✅ route examples/OpenAPI, matcher method/path/header/query/body, delay, dashboard+editor+log GUI, CLI `mock serve` | ✅ |
| CLI run lengkap (reporter json/junit/html, tags, bail, delay, certs, Docker) | ✅ | ✅ reporter json/junit/html + tags/exclude/only/folder/delay/bail/tests-only/data CSV-JSON + certs + Dockerfile image CLI | ✅ |
| CLI import + docs generate | ✅ | ✅ import auto-detect + export --format (termasuk zip/html/opencollection) + codegen + `docs generate` + `mock serve` | ✅ |
| Git Studio (clone/stage/commit/branch/pull/push/stash/diff/konflik) | ✅ | 🟡 via git CLI: status/stage/unstage/commit/branch list-switch-create/pull/push (token env `NYAWIT_GIT_TOKEN` via credential helper, tidak di argv/log)/stash+pop+list/log/diff/daftar konflik/clone/init; GUI `pkg/feature/git` + CLI `git ...`; tanpa merge interaktif/penampil konflik 3-arah | 🟡 |
| AI assistant beta (chat, inline, generate script) | ✅ | ✅ penyedia OpenAI-compatible (endpoint/model/API key masked, tes koneksi, autocomplete model), chat panel, generate script, inline explain/fix script tab + terapkan kode, CLI `ai test/chat/generate-script/explain/fix/models`; key hanya settings.yaml lokal, diredaksi dari log/error, tidak ikut export | ✅ |
| Preferences lengkap, 22 tema, keybindings kustom | ✅ | 🟡 preferences per seksi General/Display/Keybindings/Proxy/Certs/AI/Beta/Cache + keybinding kustom + auto-save + zoom/font skala semua teks (poles A); 22 tema warna asli -> 6 style komponen (keputusan pengguna) | 🟡 |
| Auto-updater, notifikasi, onboarding, terminal terintegrasi, system monitor | ✅ | ✅ cek rilis GitHub + notifikasi (tanpa pasang diam-diam), notifikasi, onboarding, changelog, terminal shell sederhana, monitor CPU/RAM proses | ✅ |
| Shortcut lengkap kustom | ✅ | ✅ set lengkap (tab/sidebar/send/import/env/new/palette/zoom/preferences/quit/prettify/terminal) + kustom tersimpan | ✅ |
| Multi-tab, history, environments UI, import auto-detect + export YAML GUI | ✅ | ✅ | ✅ |
| CLI send/run/import/export/history | ✅ | ✅ | ✅ |

Keputusan pengguna 2026-12-14: storage sendiri **YAML**
(`nama.nyawit.yaml`/`nama.nyawit-env.yaml`/`settings.yaml`/
`history.yaml`, JSON lama dibaca + dimigrasi); import/migrasi
**Postman + Bruno** wajib (.bru hanya sumber import, bukan format
simpan); konverter di modul sendiri `pkg/migration`. Terlaksana
batch 4 v0.8.0.

## Rencana batch loop

1. ~~Auth lengkap + cookie jar + proxy/mTLS/CA + inherit~~ ✅ v0.3.0
2. ~~Protokol: WebSocket, SSE, GraphQL introspection, gRPC~~ ✅ v0.4.0 (gRPC sebagian, lihat catatan)
3. ~~Scripting JS `bru.*` + assertions UI + dynamic vars + scope variabel~~ ✅ v0.7.0 (batas di catatan batch 3)
4. ~~Migrasi+YAML: pkg/migration, import Postman/Bruno/OpenAPI/Insomnia/WSDL/cURL, storage YAML, export, codegen~~ ✅ v0.8.0 (batas di catatan batch 4)
5. ~~Collections folder CRUD/search/tags + runner UI/CLI reporter + response pane lengkap~~ ✅ v0.9.0 (batas di catatan batch 5)
6. ~~Mock server + tema banyak (sistem style komponen v0.10.0) + command palette + shortcut + session restore~~ ✅ v0.11.0 (session restore batch 5)
7. ~~Workspace + docs/examples + Git dasar + AI assist (endpoint OpenAI-compatible) + preferences~~ ✅ v0.12.0

Item yang benar-benar mustahil di GPUI/headless akan didokumentasikan di sini
dengan alasan, bukan diam-diam dilewati.

## Catatan batch 1 (v0.3.0)

- Signing murni di domain dengan vektor uji: AWS SigV4 contoh resmi
  AWS, Digest RFC 2617, OAuth1 parameter RFC 5849 (verifikasi silang
  Python), WSSE/EdgeGrid verifikasi silang Python, NTLM MD4 RFC 1320
  + NTOWFv2 contoh MS-NLMP. Handshake Digest/NTLM dan token OAuth2
  dijalankan core; smoke CLI vs server Python lokal membuktikan
  digest, cookie set/echo, OAuth2 client-credentials, NTLMv2
  (proof diverifikasi server), proxy + bypass, inherit collection,
  dan mTLS (CA kustom + P12 modern PBES2-AES, P12 legacy, PEM,
  PEM key terenkripsi).
- OAuth2 authorization-code/implicit tidak memakai webview tertanam:
  aplikasi menampilkan URL otorisasi, pengguna membuka di browser
  dan menempel code/token. Ini disengaja (GPUI tanpa webview).
- NTLMv1 (DES) tidak didukung; server modern menerima NTLMv2.
- Proxy PAC belum; manual/system/bypass sudah.

## Catatan batch 2 (v0.4.0)

- WebSocket: tokio-tungstenite ws/wss (rustls webpki roots),
  headers handshake bebas + auth subset Bearer/Basic/API key/
  OAuth2 token (Digest/NTLM/signing per-request ditolak dengan
  pesan jelas). GUI connect/send teks/ping/close + log; CLI
  `ws URL --send ... --header ...`. Kirim binary dari GUI/CLI
  belum (log binary masuk ditampilkan sebagai hex).
- SSE: parser inkremental domain (event/id/data multi-baris/
  retry/komentar, chunk memotong baris/UTF-8) + streaming
  reqwest; GUI log di panel response (Mulai/Berhenti), CLI
  `sse URL --max-events N`. Reconnect otomatis Last-Event-ID
  belum; header bisa ditulis manual.
- GraphQL: introspection standar diambil lewat mesin HTTP
  (auth/proxy/cookie/CA/mTLS ikut), docs explorer cari tipe/
  field + dokumentasi per tipe, visual builder memilih field
  root query/mutation/subscription lalu menggenerate query
  (subfield diperluas rekursif anti-siklus, argumen wajib
  ditandai komentar). CLI `graphql URL --introspect/--search/
  --query`. Builder belum mengedit argumen/variabel per field.
- gRPC dinamis tanpa codegen/protoc: file .proto dikompilasi
  protox (import relatif folder file .proto; well-known types
  ikut), pesan JSON<->protobuf proto3 JSON mapping lewat
  prost-reflect DynamicMessage, transport tonic HTTP/2
  (https = TLS webpki roots; gzip diterima). Unary,
  server-streaming, client-streaming, bidi-streaming, metadata
  (termasuk `-bin` base64) + auth subset, server reflection
  v1 dengan fallback v1alpha (list_services +
  file_containing_symbol). GUI panel gRPC (daftar method klik,
  data objek/array JSON) + CLI `grpc --proto/--reflection
  --method --data URL`. Batas jujur: belum proxy/CA kustom/
  mTLS untuk gRPC dan WebSocket (Settings jaringan hanya mesin
  HTTP/SSE/GraphQL), belum grpc-web, respons streaming
  dikumpulkan maks 1000 pesan di GUI/CLI, timeout GUI tetap
  30 detik, kirim kompresi belum (terima gzip saja).
- SOAP: body XML dan SOAP (envelope + header SOAPAction
  ter-quote otomatis) di editor/CLI (`--xml`, `--soap`,
  `--soap-action`); import WSDL menyusul batch 4.
- Pemilih jenis request di editor (HTTP/GraphQL/WebSocket/
  gRPC) tersimpan di collection (`kind` + konfigurasi gRPC);
  panel bawah tab mengikuti jenisnya.
- Verifikasi: unit/integration test parser SSE/proto/GraphQL,
  echo WebSocket lokal, SSE + introspection mock lokal, dan
  server gRPC tonic lokal (unary + 3 streaming + reflection +
  metadata auth) di core; smoke CLI lokal untuk ws/sse/
  graphql/grpc/soap.

## Catatan batch UI (v0.5.0)

- Material 3 diterapkan di pkg/ui + app + semua feature atas
  masukan pengguna (tombol berikon, komponen M3, identitas
  obsidian/cyan dipertahankan): role warna M3, state layer
  hover/focus/pressed (ripple-like; GPUI tanpa ripple), tipografi
  M3, ikon vektor SVG 33, tombol filled/tonal/elevated/outlined/
  text, icon button, extended FAB Kirim, chip, kartu, text field
  outlined/filled, tab indikator, navigation rail (memfilter
  drawer) + drawer, switch, checkbox, divider, badge, snackbar,
  dialog. Katalog: docs/COMPONENTS.md. Screenshot adalah mockup
  PIL dari token, bukan tangkapan asli. Ini bukan item paritas
  fungsi; tema lain (22 tema asli) tetap batch 6.

## Catatan batch arsitektur (v0.6.0)

- Bukan item paritas fungsi: refactor struktur ke pola eksplisit
  pengguna (DI/interface/usecase/contract/service/repository)
  tanpa mengubah perilaku. `domain` kini `model/` + `contract/`
  (trait transport & repository, termasuk contract baru
  `WebSocketTransport`/`GrpcTransport`/`SseTransport`) +
  `service/` (`AuthService`/`VariableService`/`AssertionService`)
  + `usecase/` (struct + `execute()`); `core` kini
  `repository/` (`Json*Repository`) + `transport/`
  (`ReqwestHttpTransport`/`TungsteniteWebSocketTransport`/
  `TonicGrpcTransport`/`ReqwestSseTransport`) + `service/`;
  composition root `AppContainer` di `app/src/di.rs` dan
  `pkg/cli/src/di.rs`. Alias jalur lama dipertahankan.
  Berikutnya tetap batch 3 scripting bru.* + assertions UI.

## Catatan batch 3 (v0.7.0)

- Mesin QuickJS (rquickjs 0.15) di `core/src/service/scripting/`
  di balik contract `ScriptEngine` domain; satu jembatan host
  `__host(op, json)` ditangkap closure prelude lalu dihapus dari
  global. Timeout interrupt (default 10 dtk), memori 32 MB,
  stack 512 KB. Safe = hanya `bru.*`; developer = tambahan
  `bru.getProcessEnv/cwd/fs.*` saja, tanpa `require`/`process`
  mentah (beda sadar dari Bruno yang membuka Node API penuh;
  external libs karena itu belum).
- `bru.*`: variabel semua scope, `sendRequest` sinkron
  (+callback dipanggil sebelum kembali), `runRequest` (maks
  bersarang 5), `sleep`, cookies jar, `oauth2.getToken`,
  `setNextRequest/skipRequest/stopExecution`, `visualize`,
  `console.*` tertangkap termask secret. `req.*` bisa dimutasi
  di pre-request; `res.body` ter-parse JSON bila valid.
  `test`/`expect` subset chai; test async ditolak.
- Inheritance: pre-request collection>folder>request sebelum
  substitusi variabel; post-response/assertions/tests
  request>folder>collection. Folder adalah model baru
  (`folders` di collection, `folder` di request) — folder
  bersarang/drag-drop tetap batch 5. Script collection/folder
  diedit via YAML/import, belum editor GUI khusus.
- Scope runtime>folder>collection>environment>global>dynamic;
  dynamic `$randomUUID/$guid/$randomInt/$randomIP/
  $isoTimestamp/$timestamp/$randomString`; prompt `{{?nama}}`
  CLI stdin/`--prompt` + field GUI Settings; secret dimask di
  log script/hasil test/UI. Env workspace + .env editor belum.
- GUI: tab editor Script/Tests/Assertions, tab response
  Tests/Preview (visualize HTML ditampilkan sebagai teks —
  GPUI tanpa webview), Settings script mode + variabel
  global/prompt, send lewat `ScriptedRunner`. CLI `send`/`run`
  menjalankan script; exit code non-nol bila test gagal
  (terbukti smoke lokal). Import Postman menerjemahkan
  `pm.*` -> `bru.*` (tabel docs/SCRIPTING.md); export menulis
  script apa adanya sebagai event.

## Catatan batch 4 migrasi+YAML (v0.8.0)

- Modul baru `pkg/migration` (crate `migration`): konverter format
  saja, hanya bergantung model domain. Postman import/export +
  environment dipindah dari `domain/src/service/postman.rs`
  (perilaku sama, translasi `pm.*` ikut); use case import/export
  pindah dari domain ke `pkg/migration/src/usecase.rs` karena
  domain tidak boleh bergantung konverter (siklus). App/CLI/core
  memakai `pkg/migration`; repository core berganti nama
  `Json*Repository` -> `Yaml*Repository` (alias nama lama ada).
- Storage YAML (keputusan pengguna): collection
  `collections/<slug>.nyawit.yaml`, environment
  `environments/<slug>.nyawit-env.yaml`, `settings.yaml`,
  `history.yaml`, `cookies.yaml`, `oauth2-tokens.yaml`. JSON lama
  dibaca-mundur dan dimigrasi saat muat/simpan (tulis YAML, hapus
  JSON); YAML menang bila keduanya ada. Bug lama sekalian
  diperbaiki: `Assertion::ResponseTimeBelow.max_ms` u128 -> u64
  (u128 di enum bertag tidak bisa di-deserialize serde sama
  sekali, jadi assertion itu dulu tidak terbaca dari JSON).
- Import Bruno: folder `bruno.json` + `collection.bru` +
  `folder.bru` + request `.bru` bersarang + `environments/*.bru`
  (termasuk `vars:secret`); blok meta/method/params/headers/
  auth:*/body:*/script:*/tests/assert/vars:pre-request;
  `vars:post-response` diterjemahkan jadi script `bru.setVar`.
  Batas jujur: `docs` markdown dan headers tingkat
  collection/folder dilewati (model belum punya field-nya,
  batch 7 docs), `.bru` bukan format simpan (⛔ keputusan
  pengguna) dan tidak ada export .bru.
- Import lain: Insomnia export v4 JSON (v5 YAML belum), OpenAPI
  3/Swagger 2 JSON+YAML (server/host, parameter, requestBody
  contoh/skeleton schema, security bearer/basic/apiKey/oauth2,
  tag -> folder; `$ref` lokal), WSDL 1.1 (operasi binding,
  soapAction, alamat service, skeleton element schema; parser
  XML kecil sendiri), paste cURL (tokenizer shell + opsi umum;
  auth signing dari header tidak diangkat), YAML kita, Postman
  environment. Auto-detect dari isi + nama file; folder = Bruno.
- Export: Postman v2.1, YAML kita, OpenAPI 3.0 YAML (origin ->
  servers, `{{var}}` -> `{var}`, auth -> securitySchemes;
  gRPC/WebSocket dilewati, path+method duplikat terakhir menang),
  environment YAML/Postman. Codegen: curl/httpie/JS fetch/Python
  requests/Go/Rust reqwest; auth signing/challenge diberi
  komentar, multipart Go/Rust berupa kerangka berkomentar.
- CLI: `import <file|folder> [--format ...] [--save]`,
  `import --curl ...`, `export <collection> --format
  postman|yaml|openapi [keluaran]`, `codegen <target>
  <collection|--curl ...>`; `run`/`--env` menerima YAML kita,
  JSON lama, dan format import lain. GUI: field import sidebar
  auto-detect path file/folder, tombol Export YAML per collection
  (`exports/<slug>.nyawit.yaml` di folder data). Contoh:
  `examples/collection.nyawit.yaml`,
  `examples/environment.nyawit-env.yaml`,
  `examples/bruno-collection/`.

## Catatan batch 5 collections/runner/response (v0.9.0)

- Model: folder adalah path bersarang `a/b/c` (`request.folder`
  menunjuk path), folder/collection punya auth/headers/docs,
  request punya tags/docs/examples/settings per-request. Folder
  lama satu tingkat tetap valid. Inheritance rantai folder
  akar->daun: variabel/script/assertions digabung, auth dari
  folder terdalam yang bukan Inherit, header warisan
  collection->folder (request menang). Hapus folder memindah
  request ke induk (tidak menghapus data). Drag-drop diganti
  geser naik/turun + menu pindah folder (GPUI tidak punya
  drag-drop pohon yang matang di sini).
- Settings per-request dipakai mesin: timeout menimpa global,
  max/follow redirect manual per hop, auth dibuang pada
  redirect lintas host kecuali `follow_auth_redirect`,
  URL encoding percent-encode spasi/non-ASCII.
- Watcher `notify` 8: `collections/` rekursif + `.env` folder
  data; shell polling 1 detik, auto-refresh sidebar/runner,
  `.env` menjadi variabel global secret (tidak ditulis ke
  settings.yaml). Session `session.yaml`: snapshot tab, tab
  tertutup (maks 10), recent collections, konfigurasi runner.
- Runner: rencana murni di domain (`plan_runs`: pilihan/urutan,
  folder, tag include/exclude, tests-only = request ber-tests/
  assertions termasuk warisan, iterasi data CSV/JSON), eksekusi
  `ScriptedRunner::run_plan` (delay/bail/stop/setNextRequest),
  reporter JSON/JUnit/HTML murni di domain. Data file adalah
  paritas CLI Bruno + UI kita (asli tidak punya UI data file).
- Response pane preview HTML = teks terbaca (tag/script/style
  dibuang), bukan webview; render body dibatasi 2000 baris
  dengan catatan + download untuk isi penuh. Examples tersimpan
  di request YAML; bookmark = example bernama `bookmark`.
- Import Bruno/Postman membawa docs/headers/tags/settings/
  examples yang sebelumnya dilewati; folder Postman/Bruno
  bersarang menjadi path pohon (sebelumnya diratakan `A / B`).
  Export Postman menulis description + saved response.
  Batas tersisa batch ini: OpenCollection, presets/protobuf/
  proxy/certs per collection, command palette, Docker CLI.

## Catatan batch tema/style (v0.10.0)

- Keputusan pengguna: tema = style komponen seperti
  launcher-tv, bukan ganti warna. 22 tema warna aplikasi asli
  diganti sistem style kita: lebih sedikit (6) tapi lebih
  dalam — tiap style bahasa komponennya sendiri di balik
  kontrak `ThemeStyle` pkg/ui (button/icon-button/FAB/chip/
  card/panel/text-field/tab/nav rail+drawer/backdrop),
  registry `style_of` match exhaustive, token struktural
  (radius/border/shadow/tab/nav/field/backdrop/uppercase/
  mono/translusen) + palet per style.
- Style: Material3 obsidian/cyan (pill, tab indikator,
  elevasi), Glass (translusen + aurora, radius besar),
  Brutalist (kotak, border 3px, shadow offset, uppercase),
  Soft (neumorphic pill, inset), Terminal (mono, kotak,
  scanline, tab `[ ]`, nav `>`), MinimalLight (terang,
  hairline, field underline). Fitur merender lewat kontrak
  (`components::*` dispatch ke `theme.style()`, helper fitur
  memakai `theme.tokens()`); shell menyalurkan tema ke semua
  fitur/tab, switch live di Settings, tersimpan
  `theme_style` di settings.yaml (lama tanpa field =
  Material 3).
- Mockup PIL per style docs/screenshots/style-*.png (bukan
  tangkapan asli), katalog docs/COMPONENTS.md. Sisa batch 6:
  mock server, command palette, shortcut lengkap; preferences
  lengkap + keybindings kustom tetap batch 7.

## Catatan batch 6 (v0.11.0)

- Mock server: model domain `model/mock.rs` (matcher
  method/path `{id}`+`*`/header/query/body-contains, response
  status/header/body/delay, `mock_from_collection` dari
  response examples), server HTTP kecil core
  `service/mock_server.rs` (std TcpListener thread-per-koneksi,
  HTTP/1.1 content-length + chunked, start/stop/port 0 untuk
  tes, log maks 500, 404 JSON) — bukan axum agar GUI/CLI
  sinkron tanpa runtime tambahan. GUI `pkg/feature/mock`
  (buat/clone/rename/hapus, dashboard, editor route, log,
  buat dari collection/OpenAPI; server dijalankan shell,
  tersimpan `mocks.yaml`). CLI `mock serve <file> --port`
  auto-detect OpenAPI (`mock_from_openapi`: route dari
  response contoh/schema, status sukses terkecil) atau
  collection examples. Import OpenAPI kini mengisi examples
  request dari `responses`.
- Command palette + shortcut: model domain `model/actions.rs`
  (`AppAction`, chord parse/normalisasi, keybinding bawaan +
  kustom + konflik, pencarian fuzzy palette, banding versi).
  Shell handler keyboard akar jendela mengeksekusi aksi;
  editor berhenti menelan Ctrl (anti dobel). Palette Ctrl+K
  mencari aksi/request/collection/environment/seksi settings.
  Keybinding kustom di settings.yaml, diedit per baris di
  Preferences > Keybindings.
- Preferences per seksi General/Display/Keybindings/Proxy/
  Certs/AI placeholder/Beta/Cache; auto-save toggle+delay
  (loop detik shell), onboarding pertama, notifikasi,
  changelog viewer (CHANGELOG tertanam), terminal shell
  sederhana (thread, batas 30 dtk, output dipotong 64 KiB),
  monitor proses /proc (Linux; platform lain pid saja),
  cek pembaruan GitHub Releases (thread + reqwest, hanya
  notifikasi). Zoom mengubah lebar drawer + tersimpan;
  font size tersimpan + dipakai palette (sebagian teks fitur
  masih ukuran token style — batas jujur).
- Migrasi: `OpenCollection` YAML dasar import/export
  (varian Bruno info+http diterima), ZIP export/import
  (writer/reader stored/deflate sendiri via flate2, tolak
  path traversal; isi opencollection.yaml + YAML kita +
  README), HTML docs satu file + CLI `docs generate`,
  export `--format opencollection|html|zip`, Dockerfile CLI.
- Verifikasi: 133 test (domain 70, migration 28, core 28,
  ui 7), clippy pedantic bersih, smoke CLI mock serve
  collection + OpenAPI dengan curl (200 route contoh, 404,
  log), docs generate, export ZIP/OpenCollection lalu import
  kembali. Docker image belum di-build di VM ini (tidak ada
  docker); Dockerfile multi-stage standar.

## Catatan batch 7 (v0.12.0)

- Multi-workspace: model domain `model/workspace.rs`
  (`Workspace`/`WorkspaceRegistry`), registry `workspaces.yaml`
  di folder data, workspace selain bawaan di
  `workspaces/<slug>/{collections,environments}`; workspace
  bawaan "Utama" tetap memakai folder data akar agar data lama
  tidak berpindah. Settings/history/cookies/token tetap global
  di folder data; session/mocks per workspace. Environment
  `scope: global` tinggal di folder data dan terlihat di semua
  workspace, `scope: workspace` hanya pemiliknya. Variabel
  workspace scope baru di antara environment dan global
  (`bru.get/set/deleteWorkspaceVar`). GUI: switcher di drawer,
  rail Home (overview Markdown ter-render + editor overview/
  variabel + pindah collection ke workspace lain). CLI:
  `--workspace <nama>` di mana saja + subperintah `workspace`.
- Collection settings selesai: tab Lanjutan di settings
  collection — presets (`nama | METHOD | url | Header: nilai`,
  tombol pakai preset), protobuf (`proto=`/`proto-import=`,
  path pertama jadi fallback request gRPC tanpa proto),
  proxy per collection (`proxy-mode/url/bypass`), certs mTLS
  (`cert=host=path|pass`) + CA (`ca=`) per collection yang
  menimpa global lewat `Collection::effective_settings`
  (dipakai GUI send/runner + CLI run), sumber OpenAPI
  (`openapi=`), Collection App HTML/JS (`app_html`, preview
  teks + buka browser sistem file sementara; GPUI tanpa
  webview, `bru.visualize` tetap ada). Passphrase cert tidak
  ikut export.
- OpenAPI sync/specs: collection menyimpan
  `openapi: {source, last_synced, endpoints}`; import OpenAPI
  mengisi snapshot + sumber (GUI/CLI). Cek = diff endpoint
  (+baru/−hilang/~berubah summary/operationId) tanpa mengubah
  collection; sinkron = request/folder diganti hasil import,
  settings collection dipertahankan. Rail Specs = viewer
  endpoint per collection + spec mandiri file/URL; CLI
  `openapi spec|check|sync`.
- Git Studio: parser murni domain `model/git.rs` (porcelain
  v2/log/branch), eksekusi core `service/git.rs` lewat git CLI
  sistem (status/stage/unstage/commit/branch/pull/push/stash/
  log/diff/konflik/clone/init), GUI `pkg/feature/git`, CLI
  `git ... [--dir]`. Token dari env `NYAWIT_GIT_TOKEN`/
  `GIT_TOKEN` diteruskan credential helper pembaca env —
  tidak masuk argv/log. Batas jujur: butuh git terpasang,
  tanpa merge/rebase interaktif dan penampil konflik 3-arah
  (daftar konflik + diff; selesaikan di editor lalu stage),
  pull `--ff-only`.
- AI assistant: model domain `model/ai.rs` (bangun request
  chat-completions, parse respons, mask/redact key, prompt
  chat/generate/explain/fix, autocomplete model), klien core
  `service/ai.rs` (chat + tes `GET /models`, error diredaksi).
  Preferences > AI: endpoint/model/autocomplete/API key
  (tampilan masked)/tes koneksi; rail AI: chat, generate
  script, jelaskan/perbaiki script tab aktif, terapkan kode
  ke post-response script. CLI `ai ...` (juga env
  `NYAWIT_AI_ENDPOINT/MODEL/API_KEY`). Key hanya di
  settings.yaml lokal; tidak di export/log.
- Golden/support/about: dialog About (versi, lisensi MIT,
  repo, cek pembaruan, changelog) + Preferences > About/Golden
  — semua fitur terbuka tanpa kunci lisensi. Devtools rail
  Dev: console log aplikasi (key AI diredaksi), panel performa
  (median/maks frame render, waktu kirim request, monitor
  proses). Aksi palette baru: home workspace, Git Studio, API
  specs, asisten AI, devtools, about.
- Verifikasi: 145 test (domain 77, migration 29, core 32,
  ui 7) termasuk workspace model+storage/env global/pindah
  collection, parse status git + alur repo sementara nyata,
  bangun/parse request AI + mock server chat/models + key
  tidak bocor di error, diff/sync OpenAPI. Clippy pedantic
  bersih, `cargo check -p app`, smoke CLI workspace
  create/import/move/overview, OpenAPI spec/import/check/
  sync/check, git init/status/stage/commit/branch/diff/stash/
  pop/conflicts/log, AI test/generate/models vs mock lokal.
- Sisa 🟡 yang disengaja/terdokumentasi: gRPC proxy/CA/mTLS,
  OAuth2 webview tertanam, proxy PAC, scripting external
  libs/async, Collection Apps/Git konflik tanpa webview/
  3-arah, .env editor khusus, 22 tema warna -> 6 style
  komponen, zoom/font sebagian teks. Berikutnya putaran
  poles (perintah pengguna: lanjutkan sampai sempurna).

## Catatan putaran poles A (v0.13.0)

- Review ulang semua baris tabel: sisa 🟡 yang feasible
  dikerjakan. gRPC/WebSocket kini memakai proxy (manual/
  system/PAC + bypass), CA kustom, dan mTLS per host dari
  Settings maupun per-collection (`effective_settings`), sama
  seperti HTTP/SSE/GraphQL: dial TCP sendiri (HTTP CONNECT +
  auth, SOCKS5 + auth, SOCKS4a) di `core/src/service/net.rs`,
  TLS rustls sendiri untuk wss (CA bundle + identity PEM/P12 +
  verify toggle), tonic `connect_with_connector` + 
  `ClientTlsConfig` (CA + identity) untuk gRPC. CLI `ws` dan
  `grpc` menerima flag jaringan bersama (`--proxy`,
  `--proxy-pac`, `--ca`, `--client-cert`, `--insecure`, ...).
  Batas jujur: `verify_tls=false` untuk gRPC tidak bisa di
  tonic (tanpa verifier kustom) — pakai CA kustom; proxy
  `https://` (TLS ke proxy) diperlakukan CONNECT polos.
- Proxy PAC: evaluator subset murni di domain
  (`model/pac.rs`, tanpa menjalankan JS bebas):
  `FindProxyForURL` dengan if/else-if/else, `shExpMatch`,
  `dnsDomainIs`, `isPlainHostName`, `isInNet` (host IP literal),
  `localHostOrDomainIs`, `host ==/!=`, `url.indexOf`, `&&/||/!`;
  hasil `PROXY/HTTPS/SOCKS/SOCKS5/SOCKS4/DIRECT` berurutan.
  Sumber: path file `.pac` lokal atau URL `http://` (fetch per
  request); URL `https://` PAC ditolak jelas (unduh ke file).
  Kondisi tak dikenal = false (jatuh ke cabang berikutnya).
  Mode `pac` di Preferences > Proxy + pemilih file native,
  per-collection `proxy-mode=pac` + `proxy-pac=`, CLI
  `--proxy-pac`. Berlaku HTTP/SSE/OAuth2/WS/gRPC.
- Scripting: `bru.requireLocal(path)` / `bru.importLocal`
  (mode developer saja; safe menolak) memuat file JS lokal
  sebagai modul CommonJS mini (`module.exports`/`exports.x`,
  `require` relatif folder modul, cache per path, resolusi
  persis/`.js`/`index.js`, relatif cwd collection). Test async:
  `test(name, async () => {...})` dan promise apa pun
  di-drain job QuickJS sampai selesai; top-level `await`
  didukung (script dibungkus async IIFE); `setTimeout`/
  `clearTimeout` antrean (callback jalan urut delay tanpa
  menunggu sungguhan). Promise menggantung = error jelas.
- `.env` editor GUI di rail Env: parse/render round-trip
  mempertahankan komentar/baris rusak (model domain
  `model/dotenv.rs`), validasi nama + peringatan duplikat,
  simpan menulis file + muat ulang variabel global.
- Zoom/font: faktor skala tema pkg/ui (`Theme::with_scale`,
  zoom x font/14) diterapkan ke semua ukuran tipografi
  eksplisit komponen/style/fitur + teks warisan root shell;
  berubah live dari Ctrl+=/-/0 dan Preferences > Display.
- Pemilih file native OS lewat GPUI `prompt_for_paths`
  (dialog platform yang sama seperti rfd, tanpa dependensi
  tambahan): import collection (file/folder), upload
  binary/multipart di editor Body, file .proto gRPC, CA +
  sertifikat klien + file .pac di Preferences.
- Body raw/binary: field Content-Type teks bebas di tab Body
  (selain selector data-type + tebak dari isi).
- Import Insomnia v5 YAML (`collection.insomnia.rest/5.0`):
  pohon `collection:` bersarang `children:` -> folder,
  auth/body/headers/parameters/scripts, `environments:` +
  `subEnvironments:`; auto-detect dari `type: ...insomnia...`.
- UI perfection: komponen bersama baru pkg/ui
  (`empty_state`, `loading_state`, `error_banner` + coba lagi,
  `splitter`, `scroll_area`, `with_tooltip`/
  `icon_button_tooltip` tooltip GPUI asli, model edit teks
  murni `textedit::TextCursor` ber-tes). Empty state di
  collections/history/environments/cookies/mock/runner/git/
  AI/response/WebSocket; loading kirim (panel response)/
  runner/import/AI; banner error + retry response/import/AI;
  splitter sidebar + panel response draggable, ukuran
  persisten di settings.yaml (`sidebar_width`,
  `response_height`); tooltip semua icon button; scroll
  container daftar/body/log panjang; editor berkursor +
  seleksi terlihat + clipboard Ctrl+A/C/X/V + Home/End/panah
  antar baris + Tab/Shift+Tab semua field + Esc; panah
  atas/bawah + Enter di collections & history; Esc menutup
  dialog/panel teratas (palette/settings/notifikasi/
  changelog/terminal/about); F6 siklus fokus
  editor/collections/response/history; Ctrl+V di field
  settings/collections. Spacing/alignment: state baru semua
  memakai token gap/padding/radius style aktif.
- Screenshot mockup README diperbarui (PIL dari token;
  tetap bukan tangkapan asli — jendela GPUI perlu desktop).

### Yang benar-benar mustahil / dibatasi platform (jujur)

- ⛔ Webview tertanam (Collection Apps HTML/JS, preview HTML
  response, OAuth2 browser tertanam): GPUI tidak menyediakan
  webview. Pengganti yang ada: Collection App dibuka di
  browser sistem (file sementara), preview HTML sebagai teks
  terbaca, OAuth2 auth-code/implicit via browser eksternal +
  tempel code/token. Baris terkait tetap 🟡 karena fungsi
  tercapai lewat jalur lain, bukan webview.
- ⛔ Drag-drop pohon collection: GPUI di sini tidak punya
  drag-drop pohon yang matang; diganti geser naik/turun +
  menu pindah folder + panah keyboard (fungsi setara).
- ⛔ Merge/rebase interaktif + penampil konflik 3-arah Git:
  butuh editor merge; daftar konflik + diff + stage tersedia,
  penyelesaian di editor pengguna. Baris Git tetap 🟡.
- ⛔ 22 tema warna asli persis: keputusan pengguna mengganti
  dengan 6 style komponen yang lebih dalam. Baris Preferences
  tetap 🟡 atas dasar itu saja.
- Batas lain yang disadari: PAC bukan JS penuh (subset di
  atas), sumber PAC https belum, `verify_tls=false` gRPC,
  setTimeout script tanpa delay sungguhan, kursor editor
  ditandai di teks (GPUI tanpa shaping kustom di field kita),
  screenshot mockup bukan tangkapan asli.

## Audit final v1.0.0 (putaran poles B)

Setiap baris tabel di atas ditinjau ulang pada v1.0.0. Hasil:
**47 ✅ · 4 🟡 · 0 ❌ · 1 ⛔** dari 52 baris.

Yang tetap 🟡, dengan alasan jujur (fungsi tercapai lewat jalur
pengganti, bukan bentuk persis aplikasi asli):

- **Collection Apps** — GPUI tidak menyediakan webview tertanam;
  app HTML/JS diedit + preview teks di settings Lanjutan dan
  dibuka di browser sistem dari file sementara.
- **Auth OAuth2** — semua grant + refresh + token store ada;
  authorization-code/implicit lewat browser eksternal + tempel
  code/token, bukan webview tertanam (alasan sama).
- **Git Studio** — clone/stage/commit/branch/pull/push/stash/
  diff/daftar konflik lengkap via git CLI; merge interaktif dan
  penampil konflik 3-arah butuh editor merge, penyelesaian di
  editor pengguna.
- **Preferences/tema** — preferences per seksi + keybinding kustom
  lengkap; 22 tema warna asli diganti 6 style komponen atas
  keputusan pengguna (lebih dalam dari sekadar warna).

Yang ⛔: **format .bru sebagai storage** — keputusan pengguna
2026-12-14; .bru tetap sumber import penuh, format simpan YAML
kita (`*.nyawit.yaml`).

Batas kecil lain yang disadari (bukan baris tabel): PAC subset
`FindProxyForURL` bukan JS penuh dan sumber PAC https belum,
`verify_tls=false` gRPC tidak bisa di tonic (pakai CA kustom),
`setTimeout` script tanpa delay sungguhan, drag-drop pohon
collection diganti geser+menu+panah, screenshot README mockup
token (jendela GPUI perlu desktop). Panduan pengguna:
[USER-GUIDE.md](USER-GUIDE.md); angka performa:
[PERFORMANCE.md](PERFORMANCE.md).
