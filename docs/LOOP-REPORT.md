# Laporan Loop Paritas nyawit-api-rust

Aturan pengguna: lapor setiap putaran — apa yang diubah, apa berikutnya.
UI boleh berbeda, semua fungsi aplikasi asli wajib ada. Checklist: PARITY.md.

## Putaran 1 — Review 3 AI (2026-12-14 00:00 WIB)
Diubah: inventaris aplikasi asli (rebrand fork Bruno: gRPC, WebSocket,
scripting bru.*, mock server, Git Studio, AI, 22 tema, auth lengkap),
inventaris Rust v0.2.0, checklist paritas; ditulis docs/PARITY.md.
Berikutnya: batch 1 auth lengkap + cookie jar + proxy/mTLS.

## Putaran 2 — Batch 1 v0.3.0 (commit f648916)
Diubah: auth Digest/OAuth1/OAuth2/AWS SigV4/WSSE/EdgeGrid/NTLMv2/inherit
(signing teruji vektor resmi), cookie jar CLI+GUI, proxy manual/system/
bypass, custom CA, mTLS per host (PEM/P12), 35 test lulus, clippy bersih,
smoke digest/cookie/OAuth2/NTLM/proxy/mTLS 200.
Berikutnya: batch 2 protokol WebSocket/SSE/GraphQL introspection/gRPC/SOAP.

## Putaran 3 — Batch 2 protokol (berjalan)
Diubah: sedang dibangun WebSocket, SSE, GraphQL introspection/docs/builder,
gRPC, SOAP.
Berikutnya: batch UI Material 3 + sistem ikon (masukan pengguna: tombol
berikon, komponen M3, tema obsidian/cyan dipertahankan, screenshot
diperbarui, katalog komponen), lalu batch 3 scripting bru.* + assertions UI
+ dynamic vars + scope, batch 4 import/export + codegen, batch 5
collections/runner/response, batch 6 mock/tema/palette/session, batch 7
workspace/docs/Git/AI/preferences. Loop review ulang sampai PARITY bersih.

## Putaran 4 — Batch 2 protokol v0.4.0 (commit 88d0a61)
Diubah: WebSocket (GUI+CLI), SSE streaming, GraphQL introspection/docs/
visual builder, gRPC dinamis tanpa protoc (unary+3 streaming+reflection),
SOAP/XML, kind selector HTTP/GraphQL/WS/gRPC. 58 test lulus, clippy bersih,
smoke CLI WS/SSE/GraphQL/gRPC/SOAP nyata.
Berikutnya: batch UI Material 3 + ikon, lalu batch arsitektur
DI/contract/usecase/repository.

## Putaran 5 — Batch UI Material 3 + ikon v0.5.0
Diubah: token role warna M3 obsidian/cyan + state layer +
tipografi M3 di pkg/ui, sistem ikon vektor SVG 33 ikon, komponen
M3 (tombol berikon filled/tonal/elevated/outlined/text, icon
button, extended FAB Kirim, chip, kartu, text field outlined/
filled, tab indikator, navigation rail+drawer, switch, checkbox,
divider, badge, snackbar, dialog), diterapkan app + semua
feature (tidak ada tombol teks-saja), katalog docs/COMPONENTS.md,
screenshot mockup M3 diperbarui (PIL, bukan tangkapan asli).
Berikutnya: batch arsitektur DI/contract/usecase/repository,
lalu batch 3 scripting bru.* + assertions UI.

## Putaran 6 — Batch arsitektur DI/contract/usecase/repository v0.6.0
Diubah: refactor struktur tanpa mengubah perilaku sesuai pola
repo Kotlin pengguna. Domain: `model/` + `contract/` (trait
Http/WebSocket/gRPC/SSE transport + 6 repository) + `service/`
(AuthService/VariableService/AssertionService) + `usecase/`
(SendRequest/RunCollection/Import/Export/ManageCookies/
ManageCollections/ManageEnvironments/ManageHistory/
ManageSettings, struct + execute(), constructor injection).
Core: `repository/` Json*Repository, `transport/`
Reqwest/Tungstenite/Tonic/ReqwestSse, `service/` OAuth2/TLS/
logging. DI manual `AppContainer` di app/src/di.rs +
pkg/cli/src/di.rs (komentar belajar pemetaan Hilt/Koin -> Rust),
app+CLI memakai container/use case untuk send/run/import/
export/cookies/history/settings + transport WS/gRPC. README
tabel pemetaan Kotlin -> Rust + diagram. Alias lama dipertahankan.
Berikutnya: batch 3 scripting bru.* + assertions UI + dynamic
vars + scope, lalu batch 4-7 sesuai PARITY.md.
