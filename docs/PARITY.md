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
| GraphQL introspection + docs explorer + visual builder | ✅ | ❌ | ❌ |
| gRPC (proto, metadata, streaming, reflection) | ✅ | ❌ | ❌ |
| WebSocket connect/send/log | ✅ | ❌ | ❌ |
| SSE streaming | ✅ | ❌ | ❌ |
| SOAP via WSDL import | ✅ | ❌ | ❌ |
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
| Body multipart/form/JSON/XML/text/SPARQL/binary/none | ✅ | 🟡 tanpa XML/SPARQL/binary khusus | 🟡 |
| Prettify JSON/XML, bulk-edit tabel | ✅ | 🟡 JSON saja | 🟡 |
| Format .bru + YAML/OpenCollection, folder bersarang, drag-drop, clone/copy/paste | ✅ | 🟡 JSON datar | 🟡 |
| Multi-workspace | ✅ | ❌ | ❌ |
| Collection settings (auth/headers/vars/script/tests/docs/presets/protobuf/proxy/certs) | ✅ | 🟡 auth collection saja | 🟡 |
| File-watching auto-refresh + dotenv watcher | ✅ | ❌ | ❌ |
| Snapshot/session restore tab, reopen closed, save all | ✅ | ❌ | ❌ |
| Command palette Ctrl+K, sidebar search, tags filter | ✅ | ❌ | ❌ |
| Share/export ZIP/YAML/Postman, HTML docs | ✅ | 🟡 Postman saja | 🟡 |
| Env per-collection/global/workspace, scope berlapis, secret mask, .env editor, prompt vars, dynamic vars | ✅ | 🟡 env tunggal | 🟡 |
| Scripting pre/post/tests JS `bru.*`, sandbox safe/developer, external libs | ✅ | ❌ | ❌ |
| Assertions no-code | ✅ | 🟡 domain+CLI, UI belum | 🟡 |
| Runner collection/folder (pilih, urut, delay, tags, hasil live, stop) | ✅ | 🟡 CLI run sekuensial | 🟡 |
| Response pane pretty/raw/preview HTML/hex/base64, search, copy, download, bookmark, timeline | ✅ | 🟡 pretty/raw | 🟡 |
| Cookie jar CRUD per domain + script access | ✅ | 🟡 CRUD GUI/CLI + kirim/simpan otomatis; akses script menyusul batch scripting | 🟡 |
| Import Bruno/OpenCollection/Postman/Insomnia/OpenAPI3/Swagger2/WSDL/ZIP, OpenAPI sync, API specs viewer | ✅ | 🟡 Postman saja | 🟡 |
| Export Postman/OpenCollection/OpenAPI/env/HTML docs | ✅ | 🟡 Postman saja | 🟡 |
| Code generation snippet (curl dll) | ✅ | ❌ | ❌ |
| Mock server beta (examples/OpenAPI, matcher, log) | ✅ | ❌ | ❌ |
| CLI run lengkap (reporter json/junit/html, tags, bail, delay, certs, Docker) | ✅ | 🟡 dasar | 🟡 |
| CLI import + docs generate | ✅ | 🟡 import Postman | 🟡 |
| Git Studio (clone/stage/commit/branch/pull/push/stash/diff/konflik) | ✅ | ❌ | ❌ |
| AI assistant beta (chat, inline, generate script) | ✅ | ❌ | ❌ |
| Preferences lengkap, 22 tema, keybindings kustom | ✅ | 🟡 settings dasar, 1 tema | 🟡 |
| Auto-updater, notifikasi, onboarding, terminal terintegrasi, system monitor | ✅ | ❌ | ❌ |
| Shortcut lengkap kustom | ✅ | 🟡 4 shortcut | 🟡 |
| Multi-tab, history, environments UI, import Postman | ✅ | ✅ | ✅ |
| CLI send/run/import/export/history | ✅ | ✅ | ✅ |

## Rencana batch loop

1. ~~Auth lengkap + cookie jar + proxy/mTLS/CA + inherit~~ ✅ v0.3.0
2. Protokol: WebSocket, SSE, GraphQL introspection, gRPC
3. Scripting JS `bru.*` + assertions UI + dynamic vars + scope variabel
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
