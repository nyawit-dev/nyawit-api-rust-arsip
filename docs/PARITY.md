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
| SOAP via WSDL import | ✅ | 🟡 body XML + SOAP + header SOAPAction (GUI/CLI); WSDL import batch 4 | 🟡 |
| Paste cURL jadi request | ✅ | ❌ | ❌ |
| Per-request settings (encoding, redirect auth, max redirect, timeout, tags) | ✅ | 🟡 global saja | 🟡 |
| Docs Markdown request/folder/collection | ✅ | ❌ | ❌ |
| Response examples tersimpan | ✅ | ❌ | ❌ |
| Collection Apps (HTML/JS webview) | ✅ beta | ❌ | ❌ |
| Auth none/basic/bearer/API key | ✅ | ✅ | ✅ |
| Auth inherit collection/folder | ✅ | ✅ collection (folder menyusul batch collections) | 🟡 |
| Auth digest | ✅ | ✅ MD5/SHA-256, qop auth/auth-int | ✅ |
| Auth NTLM | ✅ | ✅ NTLMv2 type1/type3 manual (v1 DES tidak) | ✅ |
| Auth OAuth1 | ✅ | ✅ HMAC-SHA1 | ✅ |
| Auth OAuth2 (auth-code/implicit/client-cred/password+refresh, browser, token store) | ✅ | 🟡 semua grant + refresh + token store; auth-code/implicit via browser eksternal + paste code/token (bukan webview tertanam) | 🟡 |
| Auth AWS SigV4 | ✅ | ✅ + session token | ✅ |
| Auth Akamai EdgeGrid (beta) | ✅ | ✅ EG1-HMAC-SHA256 | ✅ |
| Auth WSSE | ✅ | ✅ UsernameToken PasswordDigest | ✅ |
| Client certs mTLS per host + custom CA | ✅ | ✅ PEM/P12 modern+legacy per host, CA bundle | ✅ |
| Proxy manual/PAC/system + bypass | ✅ | 🟡 manual http/socks5 + bypass + system env; PAC belum | 🟡 |
| Body multipart/form/JSON/XML/text/SPARQL/binary/none | ✅ | 🟡 XML + SOAP ada; SPARQL/binary khusus belum | 🟡 |
| Prettify JSON/XML, bulk-edit tabel | ✅ | 🟡 JSON saja | 🟡 |
| Format .bru | ✅ | ⛔ tidak diperlukan atas keputusan pengguna 2026-12-14 | ⛔ |
| YAML/OpenCollection, folder bersarang, drag-drop, clone/copy/paste | ✅ | 🟡 JSON datar | 🟡 |
| Multi-workspace | ✅ | ❌ | ❌ |
| Collection settings (auth/headers/vars/script/tests/docs/presets/protobuf/proxy/certs) | ✅ | 🟡 auth+vars+script/tests/assertions collection & folder (edit via JSON/import); headers/docs/presets/protobuf/proxy/certs belum | 🟡 |
| File-watching auto-refresh + dotenv watcher | ✅ | ❌ | ❌ |
| Snapshot/session restore tab, reopen closed, save all | ✅ | ❌ | ❌ |
| Command palette Ctrl+K, sidebar search, tags filter | ✅ | ❌ | ❌ |
| Share/export ZIP/YAML/Postman, HTML docs | ✅ | 🟡 Postman saja | 🟡 |
| Env per-collection/global/workspace, scope berlapis, secret mask, .env editor, prompt vars, dynamic vars | ✅ | 🟡 scope runtime>folder>collection>environment>global>dynamic, secret mask log/UI, prompt vars CLI/GUI, dynamic vars; env workspace + .env editor belum | 🟡 |
| Scripting pre/post/tests JS `bru.*`, sandbox safe/developer, external libs | ✅ | 🟡 QuickJS safe/developer (developer hanya via bru.*), bru.* lengkap batch 3, test/expect subset chai; external libs/require + async belum | 🟡 |
| Assertions no-code | ✅ | ✅ tab Assertions editor + CLI --assert, warisan folder/collection | ✅ |
| Runner collection/folder (pilih, urut, delay, tags, hasil live, stop) | ✅ | 🟡 CLI run + setNextRequest/skip/stop/runRequest dari script; pilih/delay/tags/UI runner belum | 🟡 |
| Response pane pretty/raw/preview HTML/hex/base64, search, copy, download, bookmark, timeline | ✅ | 🟡 pretty/raw + tab Tests + Preview visualize (HTML sebagai teks, tanpa webview) | 🟡 |
| Cookie jar CRUD per domain + script access | ✅ | ✅ CRUD GUI/CLI + otomatis + bru.cookies jar get/set/delete | ✅ |
| Import Bruno/OpenCollection/Postman/Insomnia/OpenAPI3/Swagger2/WSDL/ZIP, OpenAPI sync, API specs viewer | ✅ | 🟡 Postman saja | 🟡 |
| Export Postman/OpenCollection/OpenAPI/env/HTML docs | ✅ | 🟡 Postman saja | 🟡 |
| Code generation snippet (curl dll) | ✅ | ❌ | ❌ |
| Mock server beta (examples/OpenAPI, matcher, log) | ✅ | ❌ | ❌ |
| CLI run lengkap (reporter json/junit/html, tags, bail, delay, certs, Docker) | ✅ | 🟡 dasar | 🟡 |
| CLI import + docs generate | ✅ | 🟡 import Postman | 🟡 |
| Git Studio (clone/stage/commit/branch/pull/push/stash/diff/konflik) | ✅ | ❌ | ❌ |
| AI assistant beta (chat, inline, generate script) | ✅ | ❌ | ❌ |
| Preferences lengkap, 22 tema, keybindings kustom | ✅ | 🟡 settings dasar, 1 tema Material 3 obsidian/cyan (v0.5.0) | 🟡 |
| Auto-updater, notifikasi, onboarding, terminal terintegrasi, system monitor | ✅ | ❌ | ❌ |
| Shortcut lengkap kustom | ✅ | 🟡 4 shortcut | 🟡 |
| Multi-tab, history, environments UI, import Postman | ✅ | ✅ | ✅ |
| CLI send/run/import/export/history | ✅ | ✅ | ✅ |

Keputusan pengguna 2026-12-14: storage sendiri **YAML**; import/migrasi
**Postman + Bruno** wajib (.bru hanya sumber import, bukan format simpan).

## Rencana batch loop

1. ~~Auth lengkap + cookie jar + proxy/mTLS/CA + inherit~~ ✅ v0.3.0
2. ~~Protokol: WebSocket, SSE, GraphQL introspection, gRPC~~ ✅ v0.4.0 (gRPC sebagian, lihat catatan)
3. ~~Scripting JS `bru.*` + assertions UI + dynamic vars + scope variabel~~ ✅ v0.7.0 (batas di catatan batch 3)
4. Import/export OpenAPI/Insomnia/cURL/WSDL/.bru + codegen + env import/export
5. Collections folder CRUD/search/tags + runner UI/CLI reporter + response pane lengkap
6. Mock server + tema banyak + command palette + shortcut + session restore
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
  diedit via JSON/import Postman, belum editor GUI khusus.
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
