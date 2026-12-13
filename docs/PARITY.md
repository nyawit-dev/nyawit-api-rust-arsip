# Paritas Fitur: nyawit-api (JS asli) vs nyawit-api-rust

Sumber: review 3 AI (inventaris asli di repo nyawit-dev/nyawit-api — rebrand
fork Bruno, Electron+React; inventaris Rust v0.2.0; checklist kelas
Postman/Insomnia/Bruno). Aturan pengguna: UI boleh berbeda, **semua fungsi
asli wajib ada**. Tabel ini checklist loop pembangunan.

Status: ✅ ada · 🟡 sebagian · ❌ belum · ⛔ mustahil/terdokumentasi

| Fitur | Asli | Rust | Status |
|---|---|---|---|
| HTTP request semua method | ✅ | ✅ | ✅ |
| GraphQL query+variables | ✅ | ✅ | ✅ |
| GraphQL introspection + docs explorer + visual builder | ✅ | ✅ introspection, cari tipe/field, docs per tipe, builder field root (query/mutation/subscription) | ✅ |
| gRPC (proto, metadata, streaming, reflection) | ✅ | 🟡 proto dinamis (protox+prost-reflect, tanpa protoc), metadata, unary + server/client/bidi streaming, reflection v1/v1alpha; batas di catatan batch 2 | 🟡 |
| WebSocket connect/send/log | ✅ | ✅ ws/wss, headers + auth subset, kirim teks, ping/pong, log GUI/CLI | ✅ |
| SSE streaming | ✅ | ✅ parser event/id/data/retry, log GUI + CLI `--max-events` | ✅ |
| SOAP via WSDL import | ✅ | ✅ body XML + SOAP + SOAPAction; import WSDL 1.1 (operasi binding, soapAction, skeleton schema) batch 4 | ✅ |
| Paste cURL jadi request | ✅ | ✅ parser cURL (opsi umum, auth/body/form/multipart) CLI `import --curl` + auto-detect teks | ✅ |
| Per-request settings (encoding, redirect auth, max redirect, timeout, tags) | ✅ | ✅ tab Settings editor + CLI send; dipakai mesin (auth dibuang lintas host kecuali follow-auth) | ✅ |
| Docs Markdown request/folder/collection | ✅ | ✅ field docs + render sederhana (heading/list/code/quote) GUI + import Bruno/Postman | ✅ |
| Response examples tersimpan | ✅ | ✅ simpan/bookmark/list/klik muat di panel response, import saved response Postman | ✅ |
| Collection Apps (HTML/JS webview) | ✅ beta | ❌ | ❌ |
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
| Proxy manual/PAC/system + bypass | ✅ | 🟡 manual http/socks5 + bypass + system env; PAC belum | 🟡 |
| Body multipart/form/JSON/XML/text/SPARQL/binary/none | ✅ | ✅ semua termasuk SPARQL + Binary file (editor/CLI/mesin) | ✅ |
| Prettify JSON/XML, bulk-edit tabel | ✅ | ✅ prettify JSON/XML + tabel/bulk-edit params/headers + data-type selector | ✅ |
| Format .bru sebagai storage | ✅ | ⛔ keputusan pengguna 2026-12-14: .bru hanya sumber import (✅ batch 4), format simpan YAML kita | ⛔ |
| YAML/OpenCollection, folder bersarang, drag-drop, clone/copy/paste | ✅ | 🟡 YAML kita ✅, pohon folder bersarang + CRUD/clone/copy-paste/geser/pindah GUI ✅ (drag-drop diganti geser+menu, GPUI); OpenCollection belum | 🟡 |
| Multi-workspace | ✅ | ❌ | ❌ |
| Collection settings (auth/headers/vars/script/tests/docs/presets/protobuf/proxy/certs) | ✅ | 🟡 panel Settings GUI collection+folder auth/headers/vars/script/tests/assertions/docs ✅; presets/protobuf/proxy/certs per collection belum | 🟡 |
| File-watching auto-refresh + dotenv watcher | ✅ | ✅ notify: collections/*.yaml auto-refresh + .env folder data dimuat/diawasi | ✅ |
| Snapshot/session restore tab, reopen closed, save all | ✅ | ✅ session.yaml restore tab, reopen closed, save all, recent collections | ✅ |
| Command palette Ctrl+K, sidebar search, tags filter | ✅ | 🟡 sidebar search + filter tag ✅; command palette batch 6 | 🟡 |
| Share/export ZIP/YAML/Postman, HTML docs | ✅ | 🟡 YAML/Postman/OpenAPI ✅; ZIP + HTML docs belum | 🟡 |
| Env per-collection/global/workspace, scope berlapis, secret mask, .env editor, prompt vars, dynamic vars | ✅ | 🟡 scope runtime>folder>collection>environment>global>dynamic, secret mask log/UI, prompt vars CLI/GUI, dynamic vars; env workspace + .env editor belum | 🟡 |
| Scripting pre/post/tests JS `bru.*`, sandbox safe/developer, external libs | ✅ | 🟡 QuickJS safe/developer (developer hanya via bru.*), bru.* lengkap batch 3, test/expect subset chai; external libs/require + async belum | 🟡 |
| Assertions no-code | ✅ | ✅ tab Assertions editor + CLI --assert, warisan folder/collection | ✅ |
| Runner collection/folder (pilih, urut, delay, tags, hasil live, stop) | ✅ | ✅ GUI runner (pilih/urut/delay/tag/folder/bail/tests-only/data file/config tersimpan/live+timeline/stop) + CLI setara | ✅ |
| Response pane pretty/raw/preview HTML/hex/base64, search, copy, download, bookmark, timeline | ✅ | ✅ semua + header status/waktu/ukuran, layout v/h, error card, examples, render cap (preview HTML sebagai teks, GPUI tanpa webview) | ✅ |
| Cookie jar CRUD per domain + script access | ✅ | ✅ CRUD GUI/CLI + otomatis + bru.cookies jar get/set/delete | ✅ |
| Import Bruno/OpenCollection/Postman/Insomnia/OpenAPI3/Swagger2/WSDL/ZIP, OpenAPI sync, API specs viewer | ✅ | 🟡 Bruno folder/Postman+env/Insomnia v4/OpenAPI3/Swagger2/WSDL/cURL/YAML ✅ auto-detect; OpenCollection/ZIP/OpenAPI sync/specs viewer belum | 🟡 |
| Export Postman/OpenCollection/OpenAPI/env/HTML docs | ✅ | 🟡 Postman/YAML/OpenAPI/env (YAML+Postman) ✅; OpenCollection/HTML docs belum | 🟡 |
| Code generation snippet (curl dll) | ✅ | ✅ curl/httpie/JS fetch/Python requests/Go/Rust reqwest (CLI `codegen`) | ✅ |
| Mock server beta (examples/OpenAPI, matcher, log) | ✅ | ❌ | ❌ |
| CLI run lengkap (reporter json/junit/html, tags, bail, delay, certs, Docker) | ✅ | 🟡 reporter json/junit/html + tags/exclude/only/folder/delay/bail/tests-only/data CSV-JSON + certs ✅; Docker belum | 🟡 |
| CLI import + docs generate | ✅ | 🟡 import auto-detect + export --format + codegen ✅; docs generate belum | 🟡 |
| Git Studio (clone/stage/commit/branch/pull/push/stash/diff/konflik) | ✅ | ❌ | ❌ |
| AI assistant beta (chat, inline, generate script) | ✅ | ❌ | ❌ |
| Preferences lengkap, 22 tema, keybindings kustom | ✅ | 🟡 settings dasar + sistem style komponen 6 style (Material3/Glass/Brutalist/Soft/Terminal/MinimalLight, v0.10.0); preferences lengkap + keybindings kustom belum | 🟡 |
| Auto-updater, notifikasi, onboarding, terminal terintegrasi, system monitor | ✅ | ❌ | ❌ |
| Shortcut lengkap kustom | ✅ | 🟡 4 shortcut | 🟡 |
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
6. Mock server + ~~tema banyak~~ (sistem style komponen v0.10.0, lihat catatan batch tema) + command palette + shortcut + session restore
7. Workspace + docs/examples + Git dasar + AI assist (endpoint OpenAI-compatible) + preferences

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
