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

## Keputusan pengguna 2026-12-14 — format .bru tidak diperlukan
Diubah: .bru ditandai ⛔ di PARITY.md; folder bersarang/organisasi collection tetap wajib, format penyimpanan tetap milik kita (JSON/YAML).
Berikutnya: batch scripting berjalan; batch import/export tanpa .bru.

## Keputusan pengguna 2026-12-14 — migrasi Postman+Bruno, storage YAML
Diubah: import/migrasi dari file Postman dan folder collection Bruno (.bru
sebagai sumber import saja, bukan format simpan kita) wajib; format simpan
sendiri YAML (.yaml/.yml) untuk collections/environments/settings/history,
migrasi dari JSON lama dengan baca mundur kompatibel, export YAML.
Berikutnya: batch migrasi+YAML setelah batch scripting; PARITY.md diperbarui
di batch tersebut.

## Keputusan pengguna 2026-12-14 — modul pkg/migration
Diubah: migrasi/konverter format masuk modul sendiri pkg/migration/
(Postman import, Bruno import, YAML read/write, export converters);
domain/core/app/cli bergantung ke pkg/migration untuk import/export,
migration hanya bergantung model domain.
Berikutnya: batch migrasi+YAML membangun pkg/migration setelah scripting.

## Putaran 7 — Batch 3 scripting bru.* v0.7.0
Diubah: mesin QuickJS (rquickjs) di core/src/service/scripting
di balik contract ScriptEngine domain + ExecuteScriptUseCase +
ScriptedRunner (ter-wiring AppContainer app/CLI). Sandbox safe
default/developer (developer hanya bru.getProcessEnv/cwd/fs.*,
tanpa require/process), timeout interrupt + batas memori.
Field pre/post/tests script + assertions + folder di request,
script/variabel/assertion di folder & collection, inheritance
pre collection>folder>request sebelum substitusi, post/tests
request>folder>collection. bru.* lengkap (variabel semua scope,
sendRequest sinkron+callback, runRequest, sleep, cookies jar,
oauth2 token, setNextRequest/skip/stop, visualize, console),
req/res, test/expect subset chai. Scope runtime>folder>
collection>environment>global>dynamic + dynamic vars + prompt
vars CLI/GUI + secret mask. Assertion no-code diperluas.
Editor tab Script/Tests/Assertions, response tab Tests/Preview,
Settings script mode/global/prompt vars, GUI send + CLI send/run
menjalankan script dengan exit code test gagal. Import Postman
pm.* -> bru.* + variabel collection. Contoh
examples/scripting-collection.json, docs/SCRIPTING.md.
Berikutnya: batch 4 import/export OpenAPI/Insomnia/cURL/WSDL/
.bru + codegen + env import/export, lalu batch 5-7.

## Keputusan pengguna 2026-12-14 — penamaan file YAML
Diubah: collections `nama.nyawit.yaml`, environments `nama.nyawit-env.yaml`,
data aplikasi `settings.yaml`/`history.yaml`; didokumentasikan di README
pada batch migrasi+YAML.

## Putaran 8 — Batch 4 migrasi+YAML v0.8.0
Diubah: modul baru pkg/migration (konverter saja, hanya model
domain): Postman import/export+environment dipindah dari domain
(perilaku sama), import Bruno folder .bru (bruno.json/
collection.bru/folder.bru/environments, .bru sumber import saja
sesuai keputusan pengguna), Insomnia v4, OpenAPI 3/Swagger 2,
WSDL SOAP, paste cURL, YAML kita, export Postman/YAML/OpenAPI,
codegen curl/httpie/JS/Python/Go/Rust; use case import/export
pindah ke pkg/migration. Storage YAML: collections
<slug>.nyawit.yaml, environments <slug>.nyawit-env.yaml,
settings/history/cookies/oauth2-tokens .yaml; JSON lama dibaca +
dimigrasi saat muat/simpan; repository Json* -> Yaml* (alias
lama ada). CLI import auto-detect/--format/--curl, export
--format, codegen, run dari YAML; GUI import auto-detect +
tombol Export YAML. Bug lama: max_ms assertion u128->u64 (tidak
terbaca serde). 100 test lulus (migration 25), clippy pedantic
bersih, smoke CLI import Bruno/Postman/OpenAPI/cURL --save,
export YAML/OpenAPI, codegen, run collection YAML vs server
lokal 200.
Berikutnya: batch 5 collections folder CRUD/search/tags + runner
UI/CLI reporter + response pane lengkap, lalu batch 6-7.
Batas batch ini: Insomnia v5 YAML, OpenCollection/ZIP/HTML docs,
OpenAPI sync/specs viewer, docs .bru + headers collection/folder
Bruno (lihat catatan batch 4 di PARITY.md).

## Keputusan pengguna 2026-12-14 — tema = style komponen seperti launcher-tv
Diubah: tema bukan ganti warna; tiap style punya komponen berbeda di balik
kontrak ThemeStyle di pkg/ui (button/text field/chip/card/tab/sidebar item/
panel-backdrop per style, registry exhaustive, switch live di Settings,
tersimpan settings.yaml). Style minimal: Material3 obsidian/cyan, Glass,
Brutalist/Sharp, Soft, Terminal/Retro, Minimal Light. Screenshot per style.
22 tema warna asli -> sistem style kita (lebih sedikit tapi lebih dalam).
Berikutnya: batch tema/style setelah batch 5 collections/runner.

## Putaran 9 — Batch 5 collections/runner/response v0.9.0
Diubah: pohon folder bersarang GUI (expand/collapse, CRUD
collection/folder/request, clone/copy-paste, geser+pindah
folder pengganti drag-drop), sidebar search + filter tag,
settings collection/folder (auth/headers/vars/script/tests/
assertions/docs Markdown ter-render), docs/tags/examples +
settings per-request (timeout/max-redirect/follow-redirect/
follow-auth-redirect/url-encoding dipakai mesin), inheritance
folder bersarang penuh (variabel/script/auth/header), watcher
notify collections + .env, session restore/reopen closed/
save all/recent (session.yaml), runner GUI baru
(pkg/feature/runner: pilih/urut/delay/tag/folder/bail/
tests-only/data CSV-JSON/config tersimpan/hasil live+
timeline/stop) + CLI run reporter json/junit/html, --tags/
--exclude-tags/--only/--folder/--delay/--bail/--tests-only/
--data, panel response lengkap (status/waktu/ukuran,
pretty/raw/preview-teks/hex/base64, search, copy, download,
bookmark, examples, layout v/h, timeline, error card, render
cap), editor tabel+bulk-edit params/headers, body SPARQL/
Binary, prettify JSON/XML, data-type selector, tab Docs/
Settings; import Bruno/Postman membawa docs/headers/tags/
settings/examples + folder bersarang asli. 115 test lulus,
clippy pedantic bersih, smoke CLI reporter+tags+data CSV/JSON
+tests-only+SPARQL/binary vs server lokal 200.
Berikutnya: batch 6 mock server + tema banyak + command
palette + shortcut lengkap (session restore sudah selesai di
batch 5), lalu batch 7 workspace/docs-lanjutan/Git/AI/
preferences. Batas batch ini: drag-drop diganti geser+menu,
preview HTML teks (tanpa webview), OpenCollection/presets/
protobuf-proxy-certs per collection/Docker belum.

## Putaran 10 — Batch tema/style komponen v0.10.0
Diubah: sistem style tema seperti launcher-tv sesuai keputusan
pengguna (tema bukan ganti warna). Kontrak `ThemeStyle` di
pkg/ui/src/style.rs — tiap style menyediakan button,
icon-button, FAB, chip, card, panel, text-field, tab,
sidebar/nav item (rail+drawer), backdrop; registry `style_of`
match exhaustive; token struktural per style (radius
button/card/chip/field/nav/fab, border, shadow
Elevation/GlassGlow/OffsetHard/Neumorphic/None/Hairline, tab
Indicator/Pill/Block/InsetPill/Bracket/Underline, nav
Pill/GlassPill/BlockBar/SoftInset/PromptBar/HairlineBar, field
Outlined/Glass/Boxed/Inset/TerminalBox/Underline, backdrop
Flat/Aurora/Paper/SoftWash/Scanlines/LightFlat, uppercase/mono
label, translusensi) + palet sendiri. 6 style: Material3
obsidian/cyan, Glass translusen+aurora radius besar, Brutalist
kotak border 3px shadow offset uppercase, Soft neumorphic pill
inset, Terminal mono kotak scanline tab `[ ]` nav `>`,
MinimalLight terang hairline underline. Fitur merender lewat
kontrak (components::* dispatch ke theme.style(), helper fitur
memakai theme.tokens(), tidak hardcode M3); shell menyalurkan
tema ke semua fitur/tab (set_theme), switch live di Settings
(chip per style + deskripsi), tersimpan `theme_style` di
settings.yaml (domain Settings.theme_style, lama = Material3).
Mockup PIL per style docs/screenshots/style-*.png (caption
jujur bukan tangkapan asli), katalog style docs/COMPONENTS.md.
22 tema warna asli -> 6 style lebih dalam (catatan PARITY).
Berikutnya: sisa batch 6 mock server + command palette +
shortcut lengkap, lalu batch 7 workspace/docs-lanjutan/Git/AI/
preferences. Batas batch ini: preferences lengkap +
keybindings kustom belum; jendela asli per style belum
terlihat (mockup PIL, perlu desktop pengguna).

## Putaran 11 — Batch 6 mock/palette/shortcut/preferences v0.11.0
Diubah: mock server lengkap (model domain matcher
method/path/header/query/body + response/delay, server HTTP
kecil core start/stop/log, GUI pkg/feature/mock
buat/clone/rename/hapus/dashboard/editor/log + buat dari
examples collection/OpenAPI, CLI `mock serve --port`,
mocks.yaml), command palette Ctrl+K fuzzy
aksi/request/collection/env/settings, shortcut set lengkap +
keybinding kustom tersimpan (editor + konflik), preferences
per seksi General/Display/Keybindings/Proxy/Certs/AI
placeholder/Beta/Cache, auto-save toggle+delay, onboarding,
notifikasi, changelog viewer, terminal terintegrasi,
monitor CPU/RAM proses, cek pembaruan GitHub (notifikasi
saja), OpenCollection import/export, ZIP export/import,
HTML docs + CLI `docs generate`, Dockerfile CLI, contoh
mock-collection. 133 test lulus, clippy pedantic bersih,
smoke CLI mock serve collection+OpenAPI via curl, docs
generate, export/import ZIP+OpenCollection.
Berikutnya: batch 7 workspace + docs/examples lanjutan +
Git Studio + AI assistant + preferences sisa.
Batas batch ini: zoom/font belum menskala semua teks fitur,
monitor proses penuh hanya Linux (/proc), terminal bukan
PTY penuh, AI masih placeholder preferences, Docker image
belum di-build (tidak ada docker di VM), OpenAPI
sync/specs viewer + Collection Apps belum.

## Perintah pengguna 2026-12-14 — lanjutkan sampai sempurna
Diubah: setelah batch 7, putaran poles tambahan wajib: UI perfection
(spacing/alignment, empty/loading/error states, fokus/keyboard, panel
resize, tooltip), review ulang PARITY sampai bersih, sanity performa
(startup, collection besar), docs lengkap (screenshot per style, panduan
pengguna). Selesai hanya bila paritas bersih + poles tuntas.

## Putaran 12 — Batch 7 workspace/Git/AI/OpenAPI/apps v0.12.0
Diubah: multi-workspace (registry workspaces.yaml, folder per
workspace, switcher + home overview + variabel workspace +
pindah collection, env global/workspace, CLI --workspace +
subperintah workspace), collection settings Lanjutan
(presets, protobuf, proxy/certs/CA per collection efektif
saat kirim/run, sumber OpenAPI, Collection App HTML/JS
preview+browser sistem), OpenAPI sync (sumber+snapshot,
cek diff, sinkron pertahankan settings) + API specs viewer
GUI/CLI, Git Studio via git CLI (pkg/feature/git + CLI git:
status/stage/commit/branch/pull/push token env/stash/log/
diff/konflik/clone/init), asisten AI OpenAI-compatible
(preferences endpoint/model/key masked/autocomplete/tes,
chat/generate/inline explain-fix/terapkan kode, CLI ai),
dialog About/Golden-support, devtools console + panel
performa (frame/kirim/monitor), aksi palette baru. 145 test
lulus (domain 77, migration 29, core 32, ui 7), clippy
pedantic bersih, cargo check app, smoke CLI workspace/
OpenAPI sync/git/AI mock nyata.
Berikutnya: putaran poles sesuai perintah pengguna
(lanjutkan sampai sempurna): UI perfection, review PARITY
ulang, sanity performa, docs/screenshot.
Batas batch ini: Collection Apps tanpa webview tertanam
(browser sistem), Git tanpa merge interaktif/konflik 3-arah
+ pull ff-only, AI butuh penyedia OpenAI-compatible
pengguna sendiri, .env editor khusus belum.

## Putaran 13 — Poles A paritas + UI perfection v0.13.0
Diubah: review ulang PARITY; gRPC/WebSocket memakai
proxy/CA/mTLS settings + per-collection (dial CONNECT/SOCKS
sendiri, rustls/tonic TLS, CLI ws/grpc flag jaringan), proxy
PAC subset FindProxyForURL (domain model/pac, file/URL http,
GUI + per-collection + CLI --proxy-pac) untuk HTTP/SSE/WS/
gRPC, scripting bru.requireLocal/importLocal developer +
test async/top-level await/setTimeout, editor .env GUI
(model dotenv round-trip), zoom/font skala semua teks
(Theme::with_scale), pemilih file native GPUI
import/upload/proto/CA/cert/PAC, field Content-Type bebas
raw/binary, import Insomnia v5 YAML. UI perfection:
komponen empty/loading/error+retry/tooltip/splitter/
scroll-area pkg/ui, empty state semua panel utama, loading
kirim/runner/import/AI, banner error+retry, splitter
sidebar/response draggable persisten, tooltip icon button,
scroll daftar/body panjang, editor kursor/seleksi/clipboard
+ Tab/Shift+Tab, panah+Enter collections/history, Esc tutup
dialog, F6 siklus fokus. Screenshot mockup README
diperbarui. Tes baru: PAC, dotenv, net dial CONNECT lokal,
requireLocal+async, Insomnia v5, skala tema, TextCursor.
Berikutnya: putaran poles berikutnya (performa/sanity/docs
lanjutan) sesuai perintah pengguna.
Batas: webview tertanam mustahil di GPUI (Collection Apps/
preview/OAuth2 via browser sistem/eksternal), drag-drop
pohon diganti geser+menu+panah, Git tanpa merge interaktif/
konflik 3-arah, 22 tema warna -> 6 style (keputusan
pengguna), PAC subset bukan JS penuh + sumber https belum,
verify_tls=false gRPC tidak bisa di tonic.

## Putaran 14 — Poles B final v1.0.0 (paritas lengkap)
Diubah: sanity performa terukur (docs/PERFORMANCE.md): startup CLI
--help median 3,3 ms, import collection 1000 request 55 ms, export
YAML 39 ms/Postman 44 ms, codegen 28 ms, docs HTML 32 ms, run plan
--only/--tags ±28–30 ms, history 5000 entri 87 ms, pencarian
palette 1000 item 0,80 ms/query, RSS CLI 8,5–31 MiB (release,
VM x86_64). Hotspot diperbaiki: history dibatasi 1000 entri
terbaru (append menulis ulang history.yaml; +unit test),
search_palette hanya meng-clone hasil teratas (+tes 1000 item +
tes benchmark #[ignore]). Docs: docs/USER-GUIDE.md panduan
pengguna Bahasa Indonesia lengkap (instalasi per OS, request
pertama, collection/folder, env/scope, semua auth, body,
scripting bru.*, runner, mock, Git, AI, tema/style, migrasi
Postman/Bruno, format YAML, referensi CLI semua perintah,
shortcut, troubleshooting); README galeri screenshot 6 style +
tautan dokumentasi + status verifikasi/roadmap diperbarui;
CONTRIBUTING peta modul lengkap termasuk pkg/migration.
Audit paritas final: 52 baris = 47 ✅, 4 🟡 (Collection Apps &
OAuth2 tanpa webview GPUI, Git tanpa merge interaktif/konflik
3-arah, 22 tema warna -> 6 style keputusan pengguna), 0 ❌,
1 ⛔ (.bru hanya sumber import, keputusan pengguna). Versi
1.0.0 milestone paritas lengkap.
Verifikasi: fmt bersih, clippy workspace pedantic -D warnings
bersih, cargo test --workspace --exclude app 160 lulus
(domain 83, core 36, migration 30, ui 11; 1 benchmark ignored),
cargo check -p app lulus, smoke CLI send/run/import Bruno ke
server lokal lulus (200, run 1/1, tersimpan YAML, history
tercatat).
Berikutnya: tidak ada putaran loop tersisa — paritas bersih.
Sisa yang jujur di luar loop: verifikasi visual jendela GPUI di
desktop pengguna (screenshot masih mockup token), binary
FreeBSD/Android GUI menunggu platform GPUI.

## Ringkasan semua putaran (v0.3.0 -> v1.0.0)
- Putaran 1: review 3 AI, checklist PARITY.md.
- v0.3.0 batch 1: auth lengkap (digest/NTLM/OAuth1+2/SigV4/
  EdgeGrid/WSSE), cookie jar, proxy/CA/mTLS.
- v0.4.0 batch 2: WebSocket, SSE, GraphQL introspection/docs/
  builder, gRPC dinamis + reflection, SOAP/WSDL.
- v0.5.0: UI Material 3 + ikon vektor berikon semua tombol.
- v0.6.0: arsitektur eksplisit ala Kotlin (DI manual, contract
  trait, usecase struct+execute, service, repository).
- v0.7.0 batch 3: scripting bru.* QuickJS sandbox, inheritance
  collection/folder, assertions, scope variabel penuh.
- v0.8.0 batch 4: pkg/migration (Postman/Bruno/OpenAPI/
  Insomnia/WSDL/cURL import, export + codegen), storage YAML
  *.nyawit.yaml/*.nyawit-env.yaml.
- v0.9.0 batch 5: collections pohon bersarang, runner GUI+CLI
  reporter, response pane lengkap, session restore.
- v0.10.0: sistem style tema per-komponen 6 style (kontrak
  ThemeStyle di pkg/ui).
- v0.11.0 batch 6: mock server, command palette, shortcut
  kustom, preferences, OpenCollection/ZIP/HTML docs.
- v0.12.0 batch 7: multi-workspace, Git Studio, AI assistant,
  OpenAPI sync/specs, Collection Apps, devtools.
- v0.13.0 poles A: proxy/CA/mTLS WS+gRPC, PAC, scripting
  requireLocal/async, editor .env, Insomnia v5, UI perfection
  (empty/loading/error/tooltip/splitter/fokus/keyboard).
- v1.0.0 poles B final: performa terukur + 2 optimasi, panduan
  pengguna + PERFORMANCE.md, audit paritas final 47✅/4🟡/1⛔.

## Putaran 14 — Perombakan UI v1.1.0 (isu tes pengguna 2026-12-14)
Diubah: (1) Responsif — breakpoint dari viewport, sidebar drawer
auto-ciut <1100px + toggle manual, lebar drawer maks 38% viewport,
rail scroll, konten utama region scroll, tab strip scroll-horizontal,
panel response maks 60% tinggi, status bar truncate, min window
880x540; semua feature flex/min_w_0/wrap/truncate/scroll (editor URL
bar wrap, tabel params/headers, response scroll-x + layout horizontal
menumpuk sempit, pohon collections indent maks 6 level, runner/mock/
git/websocket/grpc/cookies/history/environments). (2) Dropdown
overlay — primitif overlay_menu/menu_panel/menu_item/select_trigger +
Breakpoint di pkg/ui (deferred+anchored snap_to_window, flip otomatis);
editor 6 menu (method/jenis/auth/body/data/GraphQL) + mock method +
selector Env/Style tab bar + palette/settings/notifikasi/changelog/
about/onboarding semua melayang, nol reflow, Esc/klik-luar menutup.
(3) Ikon digambar ulang khas Nyawit (takik pelepah, tulang daun,
buah sawit; settings jadi slider berknob buah) 33 -> 47 ikon.
(4) Poles state hover/pressed/focus, transisi fade-slide overlay,
tooltip icon-only, screenshot mockup diperbarui (menu overlay terbuka).
Packaging installer native (.deb/.dmg/setup .exe) ikut masuk commit.
Verifikasi: fmt bersih, clippy workspace pedantic bersih, 163 test
lulus, cargo check -p app lulus. Visual belum terverifikasi (headless)
— perlu tes Tuan: menu di tepi jendela, klik-luar/Esc, jendela
1024px, nested scroll.
Berikutnya: push + rilis v1.1.0 agar Tuan tes ulang; poles dari
temuan visual Tuan.

## Refactor bertahap v1.2.0 — Tahap 1: registry route
Diubah: `app/src/route.rs` baru — Route/PanelRoute/Surface/BetaGate
+ MODE_TABLE mode->(surface,panel) sebagai data (id/label/ikon/gate/
shortcut per baris); rail dirender dari tabel; render area utama
match Surface; gate beta mati = halaman eksplisit "fitur nonaktif"
(D3, tombol ke Preferences > Beta + kembali workbench); tab bar
disembunyikan di halaman non-workbench (D4); Ctrl+Shift+1..9
navigasi (1 Semua, 2 Home, 3 Koleksi, 4 Runner, 5 Mock, 6 Git,
7 Specs, 8 AI, 9 Env) lewat satu pintu `navigate()`.
Berikutnya: tahap 2 pecah file raksasa.

## Refactor tahap 2: pecah file raksasa + state per layar
Diubah: app/src/main.rs 6.712 -> ~117 baris; method Shell dipindah
mekanis ke modul per tanggung jawab (shell/workbench/services/
workspace/ai/devtools_svc/actions/runner_svc/settings_svc/
transport/sidebar/screens/screens2/tabbar/settings_render/
overlays_render/render/state), semua <~560 kecuali
settings_render 826 (dipecah di tahap 6 nested settings).
State Shell 77 field rata -> sub-struct NavState/WorkbenchState/
PanelViews/AiState/SpecState/WorkspaceState/SettingsUiState/
OverlayUiState/DevtoolsState/ServiceState. Editor lib.rs
2.023 -> 310 (view/keyboard/codec/menus/tabs_render/kv/
graphql_render/render_root, maks 293); collections 1.984 -> 135
(view/keyboard/settings_svc/codec/actions_render 464/
tree_render/settings_render/render_root). Perilaku sama.
Berikutnya: putaran Voyager (Screen/Navigator/komponen struct),
lalu tahap 3 drawer/top bar.

## Putaran Voyager: Screen/Navigator/komponen struct
Diubah: trait `Screen` (identity route/title/icon/shortcut/gate,
associated Model=ScreenModel + Intent, render, lifecycle
on_enter/on_exit/on_dispose) di app/src/screen.rs; struct per
halaman Home/Mock/Git/Specs/AI/Devtools + SettingsScreen per
seksi, terdaftar lewat page_screen(route)+MODE_TABLE; render
halaman lewat struct Screen; navigate()/go_back() memanggil
lifecycle; `Navigator<T>` stack (Alt+Kiri pop) menggantikan
field section; `TabNavigator<Tab>` workbench (select/next/
previous dipakai aksi tab); `OverlayHost<T>` disiapkan tahap 4;
AiIntent+dispatch_ai satu pintu. pkg/ui/src/component.rs:
trait Component + struct builder Button/NavRailItem/Chip/
SectionTitle/EmptyState (disabled opacity+tab_index -1, aktif
tab_index 0), dipakai rail + halaman beta. Pemetaan Voyager->
Rust didokumentasikan di docs/UI-MAP.md §13 + README arsitektur,
komentar belajar Bahasa Indonesia di definisi kontrak.
Berikutnya: tahap 3 drawer/top bar/konten penuh.

## Refactor tahap 3: drawer/top bar/konten penuh
Diubah: drawer mengikuti rail saja (satu PanelRoute); panel
"Semua" ber-tab Koleksi/Env/Cookie/Riwayat (Koleksi pertama,
default) tidak lagi menumpuk 5 panel; switcher workspace hanya
di panel Koleksi; panel konteks Home/Git/Specs/AI/Mock/Devtools
berisi penjelasan (tidak kosong). Drawer ciut (<1100/manual):
klik rail/toggle membuka panel sebagai overlay sementara (D2,
klik luar/Esc/tombol tutup), layout tidak bergeser. Top bar
ramping: Env + Palette + overflow saja; Save all/reopen/style/
terminal/notifikasi/settings pindah menu overflow (primitif
menu_panel/menu_item pkg/ui), Settings juga tetap di rail.
Halaman non-workbench: header ikon+judul screen + aksi yang
sama (tab bar tetap sembunyi D4). Konten mengisi jendela:
workbench editor flex_1 scroll sendiri + splitter + response,
halaman flex_1 scroll wrapper min_h_full, panel drawer flex_1.
Berikutnya: tahap 4 overlay stack.

## Refactor tahap 4: overlay stack
Diubah: 10 flag boolean overlay (palette/settings/notifikasi/
changelog/about/env/style/overflow/panel/terminal) -> satu
`OverlayHost<Overlay>` stack di OverlayUiState (open/close/
toggle/is_open); render mengiterasi stack, prioritas deferred
= 10+indeks stack (z-order = urutan buka), Esc menutup teratas
saja (satu urutan), klik luar menutup overlay itu sendiri.
Terminal tetap dock layout tetapi ikut stack demi urutan Esc;
onboarding modal teratas di luar stack (tidak bisa Esc, R4
disadari). Menu Env/Style/Overflow memakai primitif
menu_panel/menu_item pkg/ui. Method OverlayHost mati dihapus.
Berikutnya: tahap 5 WorkbenchState identitas stabil.

## Refactor tahap 5: identitas dokumen stabil
Diubah: Tab punya id stabil `doc-<n>` + origin
(workspace+collection+request); WorkbenchState fresh_id/
find_origin; session.yaml memersist tab_ids+tab_origins
(sejajar tabs, sesi lama tetap terbaca, ada test serde).
`open_request()` satu pintu: sudah terbuka (origin sama) ->
fokus tab itu; belum -> tab baru + fokus (tab tunggal kosong
belum dirty dipakai ulang); dipakai collections, palette, dan
riwayat (origin "(riwayat)" nama+URL). Error simpan sesi kini
tampil di status bar, tidak ditelan.
Berikutnya: tahap 6 settings nested + restore + deep link.

## Refactor tahap 6: settings nested + restore + deep link
Diubah: Settings nested navigator (Navigator<PrefSection>):
kedalaman 1 daftar seksi (menu_item pkg/ui), klik push ke isi
seksi, tombol "← Semua pengaturan" pop kembali; go_section
untuk lompat langsung (beta/AI/palette). settings_render
857 -> 94 + settings_arms 484 + settings_arms2 373 (arm per
seksi). Restore: session.yaml surface_mode/panel_all_tab/
settings_section dipersist tiap navigasi/persist_session dan
dipulihkan saat start (surface, sub-tab panel Semua, seksi
settings terakhir). Deep link nyawit:// diparse di domain
(parse_deep_link + test: page/request/settings, percent-decode)
dan diterapkan dari argumen CLI (nyawit-api nyawit://settings/
proxy) maupun command palette (ketik link + Enter); request
deep link membuka tab idempoten tahap 5.
Berikutnya: quick wins + v1.2.0.

## Quick wins (menyertai tahap 1-6)
Diubah: base64/percent_decode/slug/dotenv satu implementasi
(domain::encoding base64_encode/decode_result/decode,
percent_decode(plus_as_space), slugify; auth/response_tools/
migration-curl/core-net/mock/storage/workspace/deeplink
mendelegasi; core parse_dotenv -> DotEnvDocument::entries,
unquote dotenv diperbaiki untuk quote+komentar ekor).
propagate_theme satu fn (dulu duplikasi 2x); ThemedView di
pkg/ui menggantikan salinan set_theme 11 feature; komponen
struct Field dipakai setting_field; cache pretty/highlight
body response per hash(body+mode) Rc; dead code terbukti
dihapus (primary_button/ghost_button/snackbar/dialog_surface
0 pemanggil, method OverlayHost mati; alias Json* tidak
ditemukan di kode saat ini); disabled+tab_index di
Button/Chip/Field/menu_item; error simpan (settings/session/
collection/env/cookie/mock/registry) tampil di status bar
lewat report_save, tidak lagi let _ =.
Berikutnya: rilis v1.2.0 + bundle.

## Refactor selesai — v1.2.0
Semua tahap 1-6 + putaran Voyager + quick wins ter-commit
per tahap, verifikasi tiap tahap (fmt, clippy workspace
pedantic -D warnings, test workspace tanpa app: 165 test
lulus [85 domain + 30 migration + 36 core + 14 cli],
cargo check -p app). Visual belum terverifikasi headless —
perlu tes Tuan dari tangkapan layar: panel Semua ber-tab,
overlay ciut, menu overflow, Settings nested, halaman beta
nonaktif, buka request idempoten, restore + deep link.
Berikutnya: push + rilis v1.2.0 atas persetujuan Tuan.

## Putaran perbaikan UI — v1.2.1 (tangkapan layar v1.2.0)
Diubah: URL bar satu baris ~40px (field compact baru di
pkg/ui TextField.compact: tanpa label/supporting, label jadi
placeholder; hint shortcut jadi tooltip Kirim; pill
jenis/method px_3, label jenis tanpa prefiks "Jenis:");
editor+response flex-fill (split default 55/45 proporsional
dari tinggi jendela, nilai splitter tersimpan dibatasi
25..65%; konten tab editor scroll di panel, body response
flex_1 scroll, empty_state terpusat flex_1); rail rapat
(indikator 52x28, label Devtools utuh + tooltip NavRailItem,
daftar mode scroll sendiri, header/footer terpaku, Settings
di bawah divider); drawer import terlipat (import_open,
Ctrl+O membuka), empty_state_compact, pencarian compact,
scroll bersarang collections dihapus. Pola Voyager
Screen/komponen class dipertahankan.
Berikutnya: tes visual Tuan dari tangkapan layar v1.2.1.

## Putaran perbaikan CI + import Bruno — v1.2.2
Diubah: sinkron main 7322b61 (commit Tuan); channel
rust-toolchain.toml jadi "stable" (nama ber-target
windows-gnu memerahkan semua runner CI), .cargo/config.toml
per-mesin keluar repo + .gitignore + .example; import Bruno
tahan banting (rekursif bersarang, .BRU huruf besar, folder
induk -> subfolder bruno.json, bruno.json/satu .bru langsung,
opencollection.yml, BOM/CRLF, path berkutip, file rusak
dilewati dengan peringatan tampil di UI, error menyebut
folder yang dicari). ImportedCollection.warnings baru.
Berikutnya: Tuan pull (salin .cargo/config.toml dari
.example bila perlu) lalu buka lagi proyek Bruno-nya.

## Putaran perbandingan Bruno — Ronde 1 (CI + import Bruno + pengelompokan + penyederhanaan)
Peran: UI/UX membandingkan UI kita vs fork Bruno Tuan;
Development mengimplementasikan; Review memeriksa
pengelompokan/kualitas/pola Voyager; QA verifikasi
build/tes/fixture import Bruno.
### Yang dikerjakan
- Sinkron main 7322b61; CI diperbaiki (channel toolchain
  "stable", .cargo/config.toml per-mesin keluar repo +
  .example, error clippy dari commit yang belum terverifikasi
  CI dibereskan) -> v1.2.2.
- Import proyek Bruno diperbaiki: rekursif bersarang, .BRU
  huruf besar, folder induk -> subfolder bruno.json, file
  bruno.json/satu .bru langsung, opencollection.yml, BOM/CRLF,
  path berkutip, file rusak dilewati dengan peringatan tampil,
  error menyebut folder yang dicari. Tes fixture nyata baru.
- app/src dikelompokkan per fungsi (8 folder + mod.rs; root
  hanya main.rs + di.rs), commit mekanis terpisah.
- Penyederhanaan ala Bruno v1.3.0: rail dihapus, drawer
  ber-tab Koleksi/Env/Cookie/Riwayat, top bar Env+overflow,
  halaman Home/Git/Specs/AI/Devtools/Mock + Runner + terminal
  + notifikasi + onboarding + pemilih style disembunyikan,
  urutan sub-tab editor ala Bruno, densitas rapat.
### Kendala
- Visual tidak bisa diverifikasi di VM headless; penilaian
  akhir dari tangkapan layar Tuan.
- Kode halaman yang disembunyikan masih ada (belum dihapus
  total) agar perubahan bisa dibalik; penghapusan total
  menunggu persetujuan setelah tampilan dinilai.
- .cargo/config.toml Tuan harus disalin ulang dari .example
  setelah pull (path absolut mesinnya).
### Berikutnya
- Ronde 2: UI/UX membandingkan hasil v1.3.0 vs fork Bruno
  dari tangkapan layar Tuan (sidebar, tab, editor, response,
  env, settings, densitas); Development menutup gap;
  Review + QA mengulang verifikasi. Berhenti bila gap kosong
  atau tinggal batas platform.

## Putaran perbandingan Bruno — Ronde 2 (cek ulang vs fork asli)
Peran: UI/UX membandingkan dengan clone fork asli
nyawit-dev/nyawit-api; Development menutup gap tersisa;
Review memeriksa pengelompokan (pemetaan 23 file, risiko
crate::* rendah); QA mengulang fmt/clippy/tes/check.
### Yang dikerjakan
- Gap ronde 1 yang sudah tertutup di v1.3.0 diverifikasi
  ulang: tanpa rail, drawer Koleksi/Env/Cookie/Riwayat,
  top bar Env+overflow, sub-tab editor urutan Bruno,
  densitas rapat, status bar minimal.
- Seksi Settings AI/Beta disembunyikan (7 seksi tampil:
  General/Display/Keybindings/Proxy/Certs/Cache/About).
- QA: fmt bersih, clippy pedantic -D warnings bersih,
  168 tes lulus, cargo check -p app bersih.
### Kendala
- Fork asli sendiri punya AI/Mock/Specs/Git/Devtools;
  menyembunyikannya adalah keputusan penyederhanaan Tuan,
  bukan karena fork tidak punya. Kode halaman tetap ada
  (tidak ditampilkan) sampai Tuan memutuskan hapus total.
- Perbandingan visual piksel-per-piksel tidak mungkin di
  VM headless; gap densitas/typografi final menunggu
  tangkapan layar v1.3.0 dari Tuan.
### Berikutnya
- Ronde 3 setelah tangkapan layar Tuan: bandingkan sidebar,
  tab, editor, response, env, settings vs fork asli;
  tutup gap; ulangi sampai gap kosong/batas platform.

## Putaran perbandingan Bruno — Ronde 3 (gap list UI/UX)
Peran: UI/UX memberi gap list terukur dari fork asli
(title bar 36px, sidebar tunggal 220-600, baris 25.6px,
tab 13px, URL bar 33.6px satu grup, sub-tab 12px underline,
status bar 24px, font base 13, radius 4-6, palet abu netral);
Development menutup gap yang aman; QA verifikasi ulang.
### Yang dikerjakan
- Urutan sub-tab editor persis Bruno: Params, Body, Headers,
  Auth, Script, Assert (bukan "Assertions"), Tests, Docs,
  GraphQL Docs, Settings.
- Env selector label polos nama env + chevron (tanpa prefiks
  "Env:"/ikon globe); tab baru ikon saja.
- Sidebar collapse ke 0 (bukan strip 44px); tombol buka di
  tab bar saat ciut.
- Header response: judul kecil + status · ms · ukuran KB
  teks polos berwarna (badge "sukses" dibuang); Copy/Download
  jadi ikon tooltip.
- QA: fmt/clippy pedantic bersih, 168 tes lulus.
### Kendala
- Gap tersisa (butuh tangkapan layar/keputusan visual):
  tab Vars + indikator count/dot sub-tab, URL bar satu grup
  border 34px tanpa kind picker, toolbar response satu baris
  penuh (chip mode + tombol lain masih ada), palet abu netral
  + font base 13 + radius 4-6 (token tema), title bar 36px
  terpisah. Semua tercatat, belum dikerjakan ronde ini agar
  perubahan token tidak menebak rasa visual.
### Berikutnya
- Ronde 4 dari tangkapan layar v1.3.0 Tuan: tutup gap token
  (palet/font/radius) dan URL bar/toolbar response; ulangi
  perbandingan sampai gap kosong/batas platform.

## Putaran perbandingan Bruno — Ronde 4 (bug Tuan + gap tersisa)
Peran: UI/UX membandingkan sidebar/editor/response vs fork
Bruno; Development mengimplementasikan; Review memeriksa
rantai flex/scroll + pola komponen; QA verifikasi build/tes.
### Yang dikerjakan
- Bug menu navigasi tidak bisa scroll: akar masalah anak
  `flex_1` di dalam kontainer scroll drawer menyusut
  mengikuti viewport, isi panel terpotong, roda mouse tidak
  menggeser apa pun. Diperbaiki: area menu satu kontainer
  `overflow_y_scroll` (flex_1 + min_h_0) membungkus kolom
  isi ber-tinggi alami; header tetap di atas. Berlaku untuk
  tab Koleksi/Env/Cookie/Riwayat + sheet Settings.
- Bug teks bawah menutupi menu: status bar kini `flex_none`
  setinggi 28px memesan ruang layout sendiri; baris isi
  `overflow_hidden` di atasnya; sidebar/drawer tidak lagi
  `h_full` yang bisa meluber ke bawah status bar. Panel
  overlay ciut mulai dari tepi kiri (inset rail lama 44px
  dibuang).
- Seleksi teks ala Bruno: klik = kursor, seret = seleksi,
  klik ganda = kata, Shift+panah/Home/End, Ctrl+A/C/X/V di
  URL, Params/Headers/Vars, Body, Docs; response read-only
  seleksi + Ctrl+A/C. Highlight seleksi + caret sungguhan
  (StyledText runs) menggantikan penanda kurung; tes model
  seleksi baru.
- Highlight `{{variabel}}` di URL, Params/Headers/Vars,
  Body JSON/raw/form/GraphQL, response: hijau ter-resolve
  (Vars/env/global/dynamic/prompt), merah belum terdefinisi;
  tokenizer + 4 tes.
- Gap Ronde 3 ditutup: URL bar satu grup bordered ~34px,
  toolbar response satu baris 34px tanpa wrap, sub-tab Vars
  (persist sebagai blok `bru.setVar` ter-marker di
  pre-request script, semantik vars:pre-request Bruno) +
  badge count Params/Headers/Vars + dot Script/Tests/Assert,
  token Material3 abu netral + font dasar 13 + radius 4-6
  (lima style lain tidak berubah).
### Kendala
- Visual + rasa seret seleksi tidak bisa diverifikasi di VM
  headless; hit-testing mouse memakai pendekatan lebar char
  mono. Penilaian akhir dari tangkapan layar/tes Tuan.
- Vars belum field domain khusus (blok script ter-marker
  penggantinya); title bar 36px terpisah belum dikerjakan.
### Berikutnya
- Ronde 5 dari tes v1.3.1 Tuan: scroll menu, seleksi teks,
  warna variabel, densitas; ulangi sampai gap kosong/batas
  platform.

## Ronde 5 — Overhaul UI/UX terukur vs Bruno (skill ui-ux-perfection)
Peran: UI/UX mengaudit token terukur dari sumber Bruno +
state komponen + semua permukaan (tiga laporan audit);
Development menutup kegagalan; Review memeriksa kontrak
komponen/token; QA di Ronde 6. Skill baru dibuat untuk loop
ini: `~/workspace/custom-skills/ui-ux-perfection` (playbook
audit token terukur, matriks state, densitas, aksesibilitas,
checklist per permukaan, publish gate). Skill itu kandidat
untuk nyawit-skill nanti, **belum** ditambahkan ke
nyawit-skill.
### Dikerjakan
- Densitas desktop: token `Density::DESKTOP` satu geometri
  keenam style (button 28/24/20, icon-button 24/22/20, chip
  24, field 30/24, menu 28, tree 26, tabel 35, status bar
  24); tidak ada lagi 40/56/32 hard-code di renderer.
- Token Bruno: ramp abu netral persis (bg #1a1a1a, mantle
  #222224, surface0 #26292b, border #2a/#333/#444/#555, teks
  #ccc/#bbb/#aaa/#999), tipografi 11/12/13/14/16/18 tanpa
  hack skala, placeholder 60%, method pastel teks polos
  lebar 52, selected/hover flat, tooltip gelap rapat,
  splitter garis 1px, ikon 14/16/20.
- State komponen: kontrak `focusable()` (tab_index +
  focus-visible ring 1px) + `apply_disabled()` di pkg/ui;
  disabled nyata di facade dan dipakai; menu/tab/field satu
  sistem (duplikat editor dihapus); helper lokal mengikuti
  kontrak yang sama.
- Navigasi jujur: registry drawer satu tabel (Koleksi/Env/
  Cookie/Riwayat/Runner, Ctrl+Shift+1..5), `go()`
  menyinkronkan tab drawer; halaman mati Home/Mock/Git/
  Specs/AI/Devtools, StyleMenu, Terminal, onboarding, seksi
  Settings AI/Beta dihapus; pintasan lama memberi pesan.
- Permukaan: tab request folder-tab, sub-tab chip terisi,
  URL caret-follow scroll, KV grid inline-edit, editor
  mengisi panel, Auth field per jenis, secret preview
  dimask, response tab Headers + toolbar wrap + panel
  scroll, collections menu konteks per baris + rename
  inline + empty-state pencarian, drawer tanpa scroll
  bersarang (env/cookie/riwayat), settings header/footer
  sticky + stepper, overlay dialog tanpa clamp 360 +
  anchor trigger, palette scroll-to-selected, satu bahasa
  Indonesia, teks token di permukaan hidup.
### Kendala
- Visual tidak terverifikasi (headless); aktivasi keyboard
  Enter/Space belum umum; scrollbar GPUI tidak bisa
  distyling; titlebar tetap native; tema terang beda bahasa
  komponen; crate mock/git masih di workspace. Semua
  tercatat sebagai FAIL di `docs/UI-STANDARDS.md`.
### Berikutnya
- Ronde 6 QA + Review: audit ulang checklist, perbaiki sisa
  kecil, tulis publish gate, bump versi.

## Ronde 6 — QA + Review publish gate (v1.4.0)
### Dikerjakan
- Audit ulang checklist Ronde 5 vs kode (grep bukti per
  baris): token 29 PASS / 7 FAIL, state komponen 7/3,
  permukaan 14/10, total 50 PASS / 20 FAIL. Vonis jujur di
  `docs/UI-STANDARDS.md`: **belum layak publish** menurut
  gate (FAIL di luar batas platform masih ada).
- Perbaikan sisa kecil: `text_sm()` terakhir di permukaan
  hidup (gRPC 3, Runner 6) diganti token tipografi;
  method_row gRPC jadi baris rapat `tree_row_h` + hover/
  active/focus-visible + empty-state method; badge state
  WebSocket setinggi chip + baris log rapat; baris Runner
  rapat + hover/active dan ikon "geser naik" diperbaiki
  (sebelumnya ChevronDown untuk dua arah); tree_item
  collections hover memakai `row_hover_bg` + active/focus;
  mode_tab response active/focus/disabled kontrak penuh.
- `docs/UI-STANDARDS.md` ditulis sebagai publish gate:
  tabel token Bruno vs sekarang, matriks state, checklist
  per permukaan, kegagalan tersisa/batas platform
  (scrollbar GPUI, titlebar native, visual headless, tema
  terang, Enter/Space).
- Versi bump 1.4.0 (workspace Cargo.toml + Cargo.lock),
  entri CHANGELOG.
- Verifikasi: `cargo fmt --check` bersih, `cargo clippy
  --workspace --all-targets -D warnings` bersih (tanpa
  warning), `cargo test --workspace --exclude app` 187
  lulus / 1 ignored, `cargo check -p app` bersih.
### Kendala
- Sama seperti Ronde 5: visual belum dilihat mata manusia;
  20 baris FAIL gate tersisa (rincian di UI-STANDARDS),
  termasuk aktivasi Enter/Space umum, cap scroll
  WebSocket/gRPC/Runner, env blob teks, cookie
  format-string, crate mati mock/git.
- Working tree Ronde 5+6 belum commit; rilis/push menunggu
  keputusan Tuan.
### Berikutnya
- Tes visual Tuan (drawer/tree, tab, URL bar, KV, response,
  settings, menu/dialog, tema terang, zoom), lalu ronde
  berikutnya menutup FAIL gate: wrapper aktivasi keyboard,
  hapus crate mock/git, panel WebSocket/gRPC/Runner mengisi
  ruang, form env/cookie terstruktur, tema terang satu
  bahasa. Publish hanya bila gate bersih di luar batas
  platform tercatat.

## Ronde 7 — Perbaikan FAIL gate Ronde 6 (v1.4.0, belum commit)
### Dikerjakan
- URL bar: latar `theme.bg` (bg halaman), ikon globe dihapus.
- Crate mati `feature-mock`/`feature-git` dikeluarkan dari
  workspace members (+ `exclude`, direktori tetap ada);
  `cargo metadata` bersih, 10 `text_sm` di sana keluar build.
- Environments: editor ternyata sudah terstruktur nama+scope+
  baris KV (audit Ronde 6 keliru menyebut blob); validasi
  diekstrak jadi fungsi murni `build_environment` + 2 tes
  (valid+secret, invalid nama/kunci kosong/duplikat), format
  simpan/event Save tidak berubah.
- Cookies: form tambah field terpisah Domain/Nama/Nilai/Path
  + tombol Tambah/Enter, validasi `build_cookie` + 2 tes,
  galat tampil, event Changed sama.
- Cap scroll dihapus: helper baru `components::scroll_fill`
  (flex_1/min_h_0); log WebSocket dan daftar method gRPC
  mengisi pane, panel hasil gRPC flex penuh, Runner tinggi
  natural di scroll drawer (tanpa scroll bersarang).
- Editor Docs: toggle Edit/Pratinjau satu pane penuh,
  tidak lagi bertumpuk.
- Aktivasi keyboard: renderer pkg/ui tidak bisa memasang
  `on_key_down` sendiri (aksi milik pemanggil), tetapi GPUI
  `Stateful::on_click` memetakan Enter/Space elemen terfokus
  ke `ClickEvent::Keyboard`. Kontrak baru: kontrol baku wajib
  `on_click`; 116 situs button/chip/icon-button/menu-item/
  switch/checkbox/select/tab dimigrasi dari `on_mouse_down`,
  stepper ikut (handler jadi ClickEvent), helper
  `components::on_activate` + trait
  `ActivatableComponent::render_activate` untuk struct
  Button/IconButton/Chip/NavRailItem. Sisa mouse-only: baris
  kustom + segmen URL (tercatat FAIL).
- Spacing: token `space::` dipakai 42x di pkg/ui
  (components+style, nilai identik grid 4px lama);
  feature/app masih utility — baris standar tetap FAIL jujur.
- `docs/UI-STANDARDS.md` diperbarui: 61 PASS / 9 FAIL
  (dari 50/20), tetap belum layak publish (visual, tema
  terang, scrollbar/titlebar platform, spacing/motion,
  keyboard baris kustom, hit target, satu sistem).
- Verifikasi: `cargo fmt --check` bersih, `cargo clippy
  --workspace --all-targets -D warnings` bersih,
  `cargo test --workspace --exclude app` 191 lulus /
  1 ignored (+4 tes baru), `cargo check -p app` bersih.
### Kendala
- Visual tetap belum terverifikasi (headless): form cookie,
  toggle Docs, pane penuh WS/gRPC, dan klik yang kini aktif
  saat mouse dilepas (on_click, bukan mouse-down) perlu
  dirasakan Tuan.
- Working tree Ronde 5+6+7 belum commit.
### Berikutnya
- Tes visual Tuan, lalu sisa gate: tema terang satu bahasa,
  spacing token feature/app, aktivasi baris kustom, hit
  target. Publish hanya bila gate bersih di luar batas
  platform tercatat.

## Ronde Reset v2 — 2.0.0-alpha.1 (2026-12-14)
Peran: UI/UX (token Hutan Malam + DESIGN-V2 + publish gate),
Development (crate ui baru, state store, shell/panel/workbench),
Review (grouping, satu tema, komponen lama tidak dipakai),
QA (fmt/clippy pedantic/test/check).
### Dikerjakan
- 6 crate: domain/core/migration/ui/app/cli; pkg/ dihapus.
- Komponen baru dari nol dengan state lengkap; satu tema.
- Workspace + collections management lengkap dengan aksi wajib.
- Layout title 36 / sidebar 272 / tab 34 / status 28.
### Kendala
- Visual belum terverifikasi headless; auth editor lengkap,
  WS/gRPC/runner/cookies UI belum dibangun ulang di alpha ini.
- Publish gate UI-STANDARDS belum lulus.
### Next
- Vonis visual Tuan dari tangkapan layar alpha; ronde berikut
  menutup gate + auth/cookies/runner.
