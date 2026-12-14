# Changelog

Format mengikuti Keep a Changelog, versi mengikuti Semantic Versioning.

## [2.0.0-alpha.4] - 2026-12-14

Perbaikan bug review alpha.2 (`docs/UI-REVIEW.md` + 21 tangkapan layar).

### Fixed
- Response sukses lama tidak lagi menutupi error request baru: response
  dikosongkan saat kirim dan error selalu diprioritaskan di panel.
- Baris bawah editor Body/Script/Tests/Docs tidak terpotong saat panel
  response tinggi; editor mengisi dan menyusut mengikuti ruangnya.
- Focus ring chip/kontrol hanya tampil untuk navigasi keyboard
  (`focus_visible`), tidak tertinggal setelah klik mouse.
- Placeholder pencarian sidebar menyesuaikan lebar sidebar.

### Added
- Editor Auth lanjutan: Digest, NTLM, OAuth 1.0, OAuth 2.0 (semua
  grant), AWS SigV4, EdgeGrid, WSSE — 12 jenis auth bisa disunting.
- Editor file `.env` mentah di tab Env (buka/sunting/simpan/muat
  ulang, validasi live).
- Zoom dan ukuran font menskala tema secara live.
- Timeline response berinci DNS, koneksi (TCP+TLS), TTFB, unduh
  body, total — dari koneksi aktual, ikut tersimpan di riwayat.

## [2.0.0-alpha.3] - 2026-12-14

Batas alpha.2 yang diakui kini dibangun: UI streaming, stop runner,
riwayat response penuh.

### Added
- UI WebSocket: hubungkan/putus, kirim pesan, ping, log arah + waktu,
  headers/auth dari editor, salin/bersihkan log.
- UI SSE: mulai/berhenti, log event (nama/data/id/retry/waktu);
  mode SSE tersimpan di settings request, stream tanpa timeout total.
- UI gRPC: skema file .proto atau server reflection, daftar
  service/method, editor pesan JSON + contoh, invoke unary dan
  streaming dengan log per pesan + metadata/trailer.
- Selector jenis request HTTP/GraphQL/WebSocket/gRPC/SSE di URL bar.
- Tombol Hentikan runner: pembatalan anggun di antara request dan
  selama delay, hasil parsial tampil langsung dan dipertahankan.
- Riwayat menyimpan response penuh (status/headers/body/timing);
  klik riwayat memulihkan request + response. Batas 200 entri,
  body maks 64 KiB per entri dengan penanda pemotongan; riwayat
  lama tetap terbaca.

## [2.0.0-alpha.2] - 2026-12-14

Perbaikan menyeluruh dari `docs/UI-REVIEW.md` + 19 tangkapan layar asli.

### Fixed
- Titlebar custom + drag + tombol jendela + ikon Windows .ico; command palette Ctrl+K.
- Body editor multi-baris + nomor baris + selector jenis body + prettify; varian RequestBody dipertahankan.
- Menu overlay dijangkar ke pemicu; tooltip disembunyikan saat overlay terbuka.
- EmptyState, chevron ganda, kolom metode rata, urutan folder natural, border tab, Badge/Chip shrink-wrap.
- Clipboard Ctrl+C/V/X/Z, klik kursor, drag-select semua field.
- Settings seksi nyata, Auth/Docs editor nyata, Response sub-tab + splitter + kartu error.
- Sidebar Cookie/Runner, Env CRUD, Riwayat filter/status, pencarian folder, resize splitter.
- Storage root vs workspace konsisten; tab overflow + konfirmasi tutup kotor; import file picker.

## [2.0.0-alpha.1] - 2026-12-14

Reset total UI: arsitektur 6 crate (domain/core/migration/ui/app/cli,
`pkg/` dihapus), komponen `ui` dibangun dari nol (tidak memakai
komponen lama), satu tema Hutan Malam (style lain dihapus, nilai
settings lama diterima sebagai alias), shell/screen/panel/workbench
baru grouped-by-function dengan kontrak Screen Voyager.

### Added
- Manage workspace lengkap: buat, buka/ganti, import, ganti nama,
  hapus, terakhir dipakai (recent).
- Manage collections menyeluruh: buat/import (Bruno/Postman/OpenAPI/
  YAML)/export YAML, folder bersarang, request CRUD + duplikat +
  pindah, environment CRUD + aktif, pencarian.
- Aksi wajib tiap entitas lewat menu konteks ⋯, toolbar, shortcut
  (Ctrl+K/B/T/W/S/Enter).
- Editor Params/Headers/Body/Auth/Docs, highlight {{variabel}},
  response status/waktu/ukuran, riwayat.

### Removed
- UI lama seluruhnya (app lama, pkg/feature/*, pkg/ui lama) dan
  lima style tema selain Hutan Malam.

## [1.4.0] - 2026-12-14

Ronde 5-6: overhaul UI/UX terukur vs Bruno + publish gate
QA. Lihat `docs/UI-STANDARDS.md` (gate: 50 PASS / 20 FAIL,
belum layak publish menurut gate) dan `docs/LOOP-REPORT.md`.

### Changed
- Densitas desktop rapat ala Bruno di semua style: token
  `Density` (button 28/24/20, icon-button 24/22/20, chip 24,
  field 30/24, menu 28, baris tree 26, tabel KV 35, status
  bar 24) menggantikan ukuran Material mobile 40/56/32.
- Token default persis Bruno: ramp abu netral, tipografi
  11/12/13/14/16/18, teks #ccc/#bbb/#aaa/#999, placeholder
  60%, method pastel teks polos, selected/hover flat,
  tooltip gelap, splitter garis 1px, ikon 14/16/20.
- State komponen lengkap di pkg/ui: focus-visible ring +
  tab_index, disabled nyata, hover/active/selected seragam;
  menu/tab/field satu sistem.
- Navigasi drawer satu registry (Koleksi/Env/Cookie/
  Riwayat/Runner); halaman mati dan UI mati dihapus;
  satu bahasa Indonesia; teks token (zoom menskalakan
  seluruh UI hidup).
- Permukaan: folder-tab request, sub-tab chip, URL
  caret-follow, KV grid inline-edit, editor mengisi panel,
  Auth per jenis, secret dimask, response tab Headers,
  collections menu konteks, settings sticky + stepper,
  overlay tanpa clamp + anchor trigger.

### Fixed
- Ikon "geser naik" Runner sebelumnya ChevronDown (sama
  dengan turun), kini ChevronUp.
- `text_sm()` terakhir di permukaan hidup (gRPC, Runner)
  diganti token tipografi; baris method gRPC, badge
  WebSocket, baris Runner/tree/mode-tab mengikuti densitas
  dan kontrak state bersama.

## [1.3.1] - 2026-12-14

Ronde 4: bug menu navigasi + seleksi teks + highlight
variabel + gap UI/UX tersisa.

### Fixed
- Menu navigasi (drawer Koleksi/Env/Cookie/Riwayat) bisa
  di-scroll: kontainer scroll membungkus kolom isi ber-tinggi
  alami (anak `flex_1` di dalam scroll sebelumnya menyusut
  mengikuti viewport sehingga isi terpotong dan roda mouse
  tidak menggeser apa pun). Header drawer tetap; teks status
  bawah memesan ruang layout sendiri (28px) dan tidak lagi
  menutupi menu.
- Teks bisa diseleksi/diblok seperti Bruno: klik menempatkan
  kursor, seret memperluas seleksi, klik ganda memilih kata,
  Shift+panah/Home/End, Ctrl+A, Ctrl+C/X/V di URL, Params/
  Headers/Vars, Body, Docs; response body read-only bisa
  diseleksi + Ctrl+A/C. Highlight seleksi + caret sungguhan
  menggantikan penanda kurung.
- `{{variabel}}` ter-highlight di URL, Params/Headers/Vars,
  Body (JSON/raw/form/GraphQL), dan response: hijau bila
  ter-resolve (Vars/env/global/dynamic), merah bila belum
  terdefinisi.

### Changed
- URL bar satu grup bordered ~34px (jenis + method + URL +
  Kirim), toolbar response satu baris 34px, sub-tab Vars
  baru + badge count/dot indikator, token Material3 abu
  netral + font dasar 13 + radius 4-6 ala Bruno (lima style
  lain tidak berubah).

## [1.3.0] - 2026-12-14

Penyederhanaan UI ala Bruno + pengelompokan kode `app/src`.

### Changed
- Layout ala Bruno: sidebar satu drawer ramping ber-tab
  Koleksi/Env/Cookie/Riwayat (tanpa rail 13 mode), top bar
  minimal (pemilih environment + menu overflow), tab request,
  baris method+URL+Kirim, sub-tab editor urutan Bruno
  (Params/Headers/Body/Auth/Script/Tests/Docs), response di
  bawah dengan splitter, status bar minimal, densitas rapat.
- `app/src` dikelompokkan per fungsi: `shell/ navigation/
  screens/ panels/ workbench/ overlays/ settings/ workspace/`
  dengan `mod.rs` tiap folder; root hanya `main.rs` (entry +
  composition) dan `di.rs`. Nama file mencerminkan fungsi
  (`screens2` -> `screens/secondary_pages.rs`, dst).

### Removed
- Dari UI (kode tetap ada, tidak ditampilkan): halaman
  Home/Git/Specs/AI/Devtools/Mock, panel Runner, terminal
  dock, notifikasi, onboarding, pemilih style di top bar
  (style tetap di Settings > Display), tombol palette
  (Ctrl+K tetap jalan). Navigasi lama ke halaman tersebut
  jatuh ke workbench Koleksi.

## [1.2.2] - 2026-12-14

### Fixed
- CI merah di semua runner: `rust-toolchain.toml` memakai
  channel `stable-x86_64-pc-windows-gnu` yang tidak dikenal
  rustup di mesin lain; sekarang `channel = "stable"` +
  rustfmt/clippy. Mesin Windows tanpa Build Tools memakai
  `rustup override set stable-x86_64-pc-windows-gnu` lokal.
- `.cargo/config.toml` (path absolut satu mesin) keluar dari
  repo dan di-gitignore; contohnya di
  `.cargo/config.toml.example`. Salin kembali ke
  `.cargo/config.toml` di mesin yang membutuhkannya.
- Membuka proyek Bruno yang gagal "tidak ada file .bru":
  pencarian `.bru` rekursif termasuk folder bersarang dalam,
  ekstensi tidak peka huruf besar/kecil (`.BRU`), folder
  induk proyek diteruskan ke subfolder ber-`bruno.json`,
  file `bruno.json` dan satu file `.bru` bisa dipilih
  langsung, folder OpenCollection (`opencollection.yml`)
  dikenali, BOM/CRLF Windows ditoleransi, path terbungkus
  tanda kutip dibersihkan. Satu file `.bru` rusak/draft
  dilewati dengan peringatan yang ditampilkan, bukan
  menggagalkan seluruh import; pesan error menyebut folder
  yang dicari dan jumlah file yang ditemukan/dilewati.

## [1.2.1] - 2026-12-14

Perbaikan UI dari tangkapan layar v1.2.0.

### Fixed
- URL bar satu baris ringkas ~40px: jenis + method + field
  URL + Kirim; label "URL" dan hint shortcut tidak lagi
  memakan ruang vertikal (hint jadi tooltip Kirim, field
  compact ber-placeholder). Pill jenis/method diperkecil.
- Ruang kosong mati di tengah hilang: editor dan response
  flex-fill tinggi jendela, split default ~55/45
  proporsional (splitter tetap bisa diseret, 25..65%),
  konten tab editor dan body response scroll di panelnya,
  empty state response terpusat di panel.
- Rail konsisten: label "Devtools" utuh + tooltip semua
  item, item lebih rapat, daftar mode scroll sendiri,
  Settings terpaku di bawah dengan divider.
- Drawer ringkas: import collection terlipat jadi satu
  tombol (field path + Pilih file/Import saat dibuka,
  Ctrl+O membuka), empty state collection kecil, field
  pencarian compact, tanpa scroll bersarang ber-cap.

## [1.2.0] - 2026-12-14

Refactor bertahap dari audit menyeluruh + Peta UI (docs/AUDIT.md,
docs/UI-MAP.md): perilaku dipertahankan, struktur dirapikan,
komponen/layar ala Voyager.

### Changed
- Registry route sebagai data (`MODE_TABLE` mode->surface/panel):
  gate beta mati = halaman eksplisit "fitur nonaktif", tab bar
  sembunyi di halaman non-workbench (header halaman pengganti),
  Ctrl+Shift+1..9 navigasi, Alt+Kiri kembali.
- File raksasa dipecah: app main.rs 6.712 -> ~120 baris (modul
  per screen/panel/overlay/service/state, maks ~590), editor
  2.023 -> 310, collections 1.984 -> 135; state Shell per layar.
- Layar/komponen ala Voyager: trait Screen (Model/Intent/
  lifecycle) + struct per halaman & seksi Settings, Navigator/
  TabNavigator/OverlayHost, komponen struct builder di pkg/ui
  (Button/Chip/Field/NavRailItem/SectionTitle/EmptyState,
  disabled + tab_index).
- Drawer mengikuti rail saja; panel Semua ber-tab
  (Koleksi/Env/Cookie/Riwayat); drawer ciut = panel overlay
  sementara; top bar ramping Env+Palette+overflow (Save all/
  reopen/style/terminal/notifikasi/settings di overflow);
  konten mengisi jendela (split flex_1).
- Overlay satu stack: urutan z = urutan buka, Esc tutup teratas.
- Buka request = tab baru + fokus, idempoten per identitas
  stabil (workspace+collection+request, dipersist di sesi).
- Settings nested navigator (daftar seksi -> isi -> kembali);
  restore surface/panel/seksi settings terakhir; deep link
  `nyawit://` dari argumen CLI dan command palette.

### Fixed
- Base64/percent-decode/slug/dotenv satu implementasi;
  cache pretty/highlight body response; propagasi tema satu
  fungsi; error simpan tampil di status bar (tidak ditelan);
  dead code wrapper lama dihapus.

## [1.1.0] - 2026-12-14

Perombakan UI dari hasil tes pengguna: responsif, dropdown overlay,
ikon khas Nyawit, installer native per platform.

### Fixed
- Dropdown/menu tidak lagi mendorong layout: semua menu (method,
  jenis request, auth, body, data, GraphQL, method mock, selector
  Env/Style, command palette, settings, notifikasi) dirender sebagai
  overlay melayang (GPUI deferred+anchored, snap/flip ke jendela),
  ditutup Esc/klik-luar.
- Responsivitas: breakpoint viewport, sidebar auto-ciut + toggle,
  konten/tab/tabel scroll, teks truncate, panel dibatasi viewport;
  nyaman 1024x600 sampai layar besar.

### Changed
- Set ikon digambar ulang dengan bahasa khas Nyawit (pelepah sawit),
  33 -> 47 ikon; state hover/pressed/focus + transisi overlay.

### Added
- Packaging installer native: .deb Linux, .dmg macOS (.app),
  setup .exe Windows (Inno Setup) di workflow rilis, di samping
  arsip portabel + checksum. Belum ditandatangani.

## [1.0.0] - 2026-12-14

Milestone paritas lengkap: audit final 52 baris paritas =
47 ✅, 4 🟡 (batas platform GPUI/keputusan pengguna, fungsi
pengganti bekerja), 0 ❌, 1 ⛔ (keputusan pengguna: .bru hanya
sumber import). Lihat docs/PARITY.md.

### Added
- Putaran poles B (final): docs/USER-GUIDE.md (panduan pengguna
  Bahasa Indonesia lengkap: instalasi per OS, request pertama,
  collection/folder, environment/scope, semua auth, body,
  scripting bru.*, runner, mock, Git, AI, tema/style, migrasi
  Postman/Bruno, format YAML, referensi CLI, shortcut,
  troubleshooting), docs/PERFORMANCE.md (benchmark terukur:
  startup CLI 3,3 ms, import collection 1000 request 55 ms,
  history 5000 entri 87 ms, pencarian palette 1000 item
  0,80 ms/query, RSS CLI 8,5–31 MiB), galeri screenshot per
  style + tautan dokumentasi di README, peta modul lengkap di
  CONTRIBUTING (termasuk pkg/migration), audit paritas final di
  docs/PARITY.md dan ringkasan semua putaran di
  docs/LOOP-REPORT.md.

### Changed
- History dibatasi 1000 entri terbaru (entri tertua dibuang saat
  append) agar biaya tulis ulang history.yaml terikat.
- Pencarian command palette tidak lagi meng-clone semua item
  cocok; hanya hasil teratas yang di-clone.

## [0.13.0] - 2026-12-14

### Added
- Putaran poles A — paritas: proxy/CA/mTLS Settings +
  per-collection kini dipakai WebSocket dan gRPC (dial
  CONNECT/SOCKS5/SOCKS4 sendiri, rustls CA kustom + mTLS;
  CLI `ws`/`grpc` menerima flag jaringan yang sama), proxy PAC
  (`FindProxyForURL` subset: shExpMatch/dnsDomainIs/isPlainHostName/
  isInNet/host==/url.indexOf, hasil PROXY/SOCKS/HTTPS/DIRECT;
  sumber file .pac lokal / URL http, GUI Preferences > Proxy +
  per-collection `proxy-pac=`, CLI `--proxy-pac`), scripting
  library lokal `bru.requireLocal`/`importLocal` (mode developer,
  CommonJS mini + cache + require relatif), test async +
  top-level await + setTimeout/clearTimeout, editor .env GUI
  (rail Env, round-trip komentar, validasi duplikat), zoom/font
  menskala semua teks (faktor skala tema pkg/ui), pemilih file
  native OS GPUI untuk import/upload binary-multipart/.proto/
  CA/sertifikat/.pac, field Content-Type teks bebas untuk body
  raw/binary, import Insomnia v5 YAML (collection bersarang +
  environments/subEnvironments).
- Putaran poles A — UI perfection: komponen bersama empty/
  loading/error-banner+retry/tooltip GPUI/splitter/scroll-area
  di pkg/ui, empty state collections/history/env/cookies/mock/
  runner/git/AI/response/WebSocket, loading kirim/runner/
  import/AI, banner error + coba lagi (response/import/AI),
  splitter sidebar + panel response draggable persisten
  (settings.yaml), tooltip semua icon button, scroll container
  daftar/body panjang, editor berkursor + seleksi + clipboard
  (Ctrl+A/C/X/V, Home/End/panah antar baris, Tab/Shift+Tab
  semua field), panah atas/bawah + Enter di collections &
  history, Esc menutup dialog/panel, F6 siklus fokus panel.
- Screenshot mockup README diperbarui (splitter, editor .env,
  content-type bebas).

## [0.12.0] - 2026-12-14

### Added
- Multi-workspace: registry `workspaces.yaml`, folder per
  workspace `workspaces/<slug>/` (bawaan "Utama" di folder
  data lama), switcher GUI + home overview Markdown + variabel
  scope workspace (`bru.getWorkspaceVar`), pindah collection
  antar workspace, environment scope global vs workspace,
  CLI `--workspace <nama>` + `workspace
  list/create/switch/overview/docs/move-collection/remove`.
- Collection settings tab Lanjutan: presets request,
  protobuf proto paths (fallback gRPC), proxy per collection,
  certs mTLS + CA per collection (menimpa global saat
  kirim/run), sumber OpenAPI, Collection App HTML/JS
  (preview teks + buka browser sistem; GPUI tanpa webview).
- OpenAPI sync + API specs viewer: sumber URL/file +
  snapshot endpoint tersimpan di collection, cek diff
  (+/−/~), sinkron mempertahankan settings collection;
  rail Specs GUI + CLI `openapi spec|check|sync`.
- Git Studio dasar via git CLI (`pkg/feature/git` + CLI
  `git`): status, stage/unstage, commit, branch
  list/switch/create, pull/push (token env
  `NYAWIT_GIT_TOKEN` via credential helper), stash/pop/list,
  log, diff, daftar konflik, clone/init.
- Asisten AI OpenAI-compatible: Preferences > AI
  (endpoint/model/autocomplete/API key masked/tes koneksi),
  panel chat + generate script + inline explain/fix script
  tab + terapkan kode, CLI `ai
  test/chat/generate-script/explain/fix/models`. API key
  hanya di settings.yaml lokal, diredaksi dari log/error,
  tidak ikut export.
- Dialog About/Golden-support (semua fitur terbuka, tanpa
  kunci lisensi), devtools console log aplikasi + panel
  performa (frame render, waktu kirim, monitor proses),
  aksi palette home/Git/specs/AI/devtools/about.

## [0.11.0] - 2026-12-14

### Added
- Mock server (beta): model domain `MockServerConfig`/`MockRoute`
  (matcher method/path pola `{id}`+`*`/header/query/body-contains,
  response status/header/body/delay), server HTTP kecil core
  (std TcpListener, start/stop/port, log request, 404 JSON),
  GUI `pkg/feature/mock` (buat/clone/rename/hapus, dashboard
  status/port/log, editor route, buat dari examples collection
  atau file OpenAPI, tersimpan `mocks.yaml`), CLI
  `mock serve collection.yaml --port 4010` (auto-detect OpenAPI
  atau `--from-openapi`). Import OpenAPI kini membawa response
  examples ke request.
- Command palette Ctrl+K: cari fuzzy aksi/request/collection/
  environment/settings, navigasi ↑/↓/Enter/Esc + klik, eksekusi
  membuka request/collection, tab baru, kirim, settings per
  seksi, import, runner, mock, terminal, export, dll.
- Shortcut lengkap + keybinding kustom tersimpan settings.yaml
  (editor per baris `slug = chord`, deteksi konflik, reset):
  Ctrl+W/Shift+W/S/Shift+S/T/Shift+T/N/K/F/O/E/1-9/Tab,
  Ctrl+Enter kirim, Ctrl+, preferences, Ctrl+=/-/0 zoom,
  Ctrl+` terminal, Ctrl+Q keluar, Alt+Shift+F prettify.
  Handler akar jendela shell; editor tidak lagi menelan Ctrl.
- Preferences per seksi General/Display (font/zoom/style)/
  Keybindings/Proxy/Certs/AI (placeholder endpoint+model)/
  Beta (toggle mock/AI/collection-apps)/Cache (ukuran+bersihkan
  cache+exports), auto-save toggle+delay, onboarding pertama,
  notifikasi dalam aplikasi, changelog viewer, terminal
  terintegrasi sederhana (perintah shell, batas 30 detik),
  monitor proses (CPU/RAM/thread via /proc), cek pembaruan
  GitHub Releases saat dibuka/manual (notifikasi saja, tidak
  memasang diam-diam).
- OpenCollection YAML dasar import/export (folder bersarang,
  headers/params/body/auth/docs/tags/examples/scripts, varian
  Bruno `info`+`http` diterima), export/import ZIP collection
  (OpenCollection + YAML kita + README; reader/writer ZIP
  stored/deflate sendiri, path traversal ditolak), dokumentasi
  HTML satu file (sidebar, detail request, examples) via export
  `--format html`, palette, dan CLI `docs generate`.
- Dockerfile image CLI (multi-stage, entrypoint
  `nyawit-api-cli`, volume /data, port mock 4010).
- Contoh `examples/mock-collection.nyawit.yaml`.

## [0.10.0] - 2026-12-14

### Added
- Sistem style tema seperti launcher-tv (keputusan pengguna:
  tema bukan ganti warna, tiap style komponennya berbeda).
  Kontrak `ThemeStyle` di `pkg/ui/src/style.rs`: tiap style
  menyediakan button, icon-button, FAB, chip, card, panel,
  text-field, tab, sidebar/nav item (rail+drawer), dan
  backdrop di balik kontrak bersama; registry `style_of`
  match exhaustive. Token struktural per style (radius
  button/card/chip/field/nav/fab, ketebalan border, jenis
  shadow, jenis tab/nav/field/backdrop, uppercase/mono label,
  translusensi) + palet warna sendiri.
- 6 style: Material3 (obsidian/cyan, pill, tab indikator,
  elevasi M3), Glass (lapisan translusen di atas backdrop
  aurora, radius besar, border lembut, tab pill), Brutalist
  (sudut keras, border 3px, shadow offset tanpa blur, label
  uppercase bold, tab blok, backdrop kertas+bar aksen), Soft
  (neumorphic pill, shadow lembut luar/dalam, field+tab cekung
  inset, backdrop wash pastel), Terminal (mono di mana-mana,
  kotak, tab kurung siku `[ label ]`, nav prompt `>`, field
  label `>`, backdrop scanline, hijau/amber di hitam),
  MinimalLight (permukaan terang, border hairline, radius
  kecil, field underline, tab underline tipis).
- Fitur merender lewat kontrak: fungsi `components::*`
  men-dispatch ke `theme.style()`, helper UI fitur memakai
  token style aktif, shell menyalurkan tema sebagai state ke
  semua fitur/tab (`set_theme`). Switch live di Settings
  (chip per style + deskripsi), tersimpan
  `theme_style: <slug>` di settings.yaml (domain
  `Settings.theme_style`, settings lama tanpa field =
  Material 3).
- Mockup PIL per style `docs/screenshots/style-*.png`
  (caption jujur di gambar: mockup dari token, bukan
  tangkapan asli), katalog style di docs/COMPONENTS.md.

## [0.9.0] - 2026-12-14

### Added
- Collections pohon bersarang GUI: folder path `a/b/c`
  expand/collapse, CRUD collection/folder/request
  (create/rename/delete/clone/copy-paste), geser naik/turun +
  menu pindah folder (pengganti drag-drop GPUI), pencarian
  sidebar + filter tag, settings collection/folder
  (auth/headers/vars/script/tests/assertions/docs Markdown
  ter-render), docs + tags + response examples per request,
  settings per-request (timeout, max redirect, follow redirect,
  follow auth redirect, URL encoding) yang benar-benar dipakai
  mesin HTTP. Inheritance folder bersarang penuh: variabel,
  script, assertion, auth (folder terdalam menang), header
  warisan collection/folder.
- File watching (`notify`): perubahan `collections/*.yaml` di
  disk auto-refresh sidebar/runner; `.env` folder data dimuat
  sebagai variabel global secret + watcher-nya. Session restore
  tab (`session.yaml`), reopen closed tab, save all, recent
  collections.
- Runner GUI (`pkg/feature/runner`): pilih collection/request,
  urutan naik/turun, delay, tag include/exclude, folder, bail,
  tests-only, data file CSV/JSON, konfigurasi tersimpan di
  session, hasil live + timeline, stop. CLI `run`:
  `--tags/--exclude-tags/--only/--folder/--delay/--bail/
  --tests-only/--data file.csv|json` dan reporter
  `--reporter json|junit|html [--reporter-output file]`.
- Panel response: header status/waktu/ukuran, mode
  Pretty/Raw/Preview (HTML sebagai teks)/Hex/Base64-decode,
  cari di body, copy, download, bookmark, simpan/list examples,
  layout vertikal/horizontal, tab Timeline per tab, kartu
  error, catatan batas render 2000 baris.
- Editor: tabel + bulk-edit Params/Headers (toggle/hapus/edit
  baris), body SPARQL + Binary (file), prettify JSON/XML,
  data-type selector raw/binary + tebak dari isi, tab Docs
  (Markdown) + Settings (tags + per-request settings).
- Import Bruno/Postman kini membawa docs, headers
  collection/folder, tags, settings per-request (Bruno), dan
  saved response Postman menjadi examples; folder bersarang
  menjadi path pohon asli. CLI `send --sparql/--binary/--tags/
  --docs/--max-redirects/--follow-auth-redirect/
  --no-url-encoding`.

## [0.8.0] - 2026-12-14

### Added
- Modul baru `pkg/migration` (crate `migration`): konverter
  format saja, hanya bergantung model domain. App/CLI/core
  memakainya untuk import/export dan baca/tulis YAML:
  - Import auto-detect: Postman collection + environment,
    folder Bruno (`bruno.json` + `collection.bru`/`folder.bru`/
    request `.bru` bersarang + `environments/*.bru` termasuk
    `vars:secret`; blok meta/method/params/headers/auth/body/
    script/tests/assert/vars), OpenAPI 3/Swagger 2 (JSON/YAML),
    Insomnia export v4, WSDL 1.1 (request SOAP + skeleton
    schema), paste cURL, YAML Nyawit.
  - Export Postman/YAML/OpenAPI 3.0 + environment YAML/Postman.
  - Codegen snippet curl/HTTPie/JS fetch/Python requests/Go/
    Rust reqwest.
  - CLI `import <file|folder-bruno> [--format ...] [--save]`,
    `import --curl ...`, `export --format postman|yaml|openapi`,
    `codegen <target> <collection|--curl ...>`; `run`/`--env`
    menerima YAML kita, JSON lama, dan format import lain.
  - GUI: field import sidebar auto-detect path file/folder,
    tombol Export YAML per collection
    (`exports/<nama>.nyawit.yaml`).
  - Contoh `examples/collection.nyawit.yaml`,
    `examples/environment.nyawit-env.yaml`,
    `examples/bruno-collection/`.

### Changed
- Storage sendiri sekarang **YAML** (keputusan pengguna
  2026-12-14): collection `collections/<nama>.nyawit.yaml`,
  environment `environments/<nama>.nyawit-env.yaml`,
  `settings.yaml`, `history.yaml`, `cookies.yaml`,
  `oauth2-tokens.yaml`. File JSON lama tetap dibaca dan
  dimigrasi otomatis ke YAML saat dimuat/disimpan (JSON lama
  dihapus). `.bru` hanya sumber import, bukan format simpan.
- Postman import/export + use case import/export pindah dari
  domain ke `pkg/migration`; repository core
  `Json*Repository` -> `Yaml*Repository` (alias nama lama ada).

### Fixed
- `Assertion::ResponseTimeBelow.max_ms` u128 -> u64: u128 di
  enum bertag tidak bisa di-deserialize serde, jadi assertion
  response-time dulu tidak terbaca balik dari JSON/YAML.

## [0.7.0] - 2026-12-14

### Added
- Scripting paritas Bruno `bru.*` (batch 3 loop paritas), mesin
  QuickJS (`rquickjs`) di `core/src/service/scripting/` di balik
  contract `ScriptEngine` domain + `ExecuteScriptUseCase`;
  `ScriptedRunner` di core, ter-wiring di `AppContainer`
  app/CLI:
  - Sandbox safe (default) / developer (Settings GUI,
    `--script-mode` CLI): timeout interrupt + batas memori/stack;
    developer membuka akses file/env proses hanya lewat `bru.*`
    (`getProcessEnv`, `cwd`, `fs.readFile/writeFile/exists`),
    tanpa `require`/`process` mentah.
  - Field `pre_request_script`/`post_response_script`/
    `tests_script`/`assertions`/`folder` di request, script +
    variabel + assertion di folder dan collection; urutan
    inheritance pre-request collection>folder>request (sebelum
    substitusi variabel), post/tests/assertions
    request>folder>collection.
  - API `bru.*`: get/set/delete Var/EnvVar/CollectionVar/
    FolderVar/GlobalVar, `sendRequest` sinkron (+callback),
    `runRequest`, `sleep`, `cookies` jar get/set/delete,
    `oauth2.getToken`, `setNextRequest`/`skipRequest`/
    `stopExecution`, `visualize`, `console.log` tertangkap;
    objek `req.*` (mutasi pre-request) dan `res.*`;
    `test`/`expect` subset chai (equal/eql/include/above/below/
    true/false/exist/lengthOf/property/status/not/rantai).
  - Scope variabel runtime>folder>collection>environment>
    global>dynamic; dynamic var `$randomUUID/$guid/$randomInt/
    $randomIP/$isoTimestamp/$timestamp/$randomString`; prompt
    variable `{{?nama}}` (CLI stdin/`--prompt`, field GUI
    Settings); secret dimask di log/UI (`!kunci=nilai` di
    environment/global, `secret: true` di collection).
  - Assertion no-code diperluas (header equals/contains, json
    exists, response time) + format teks tab Assertions.
  - Editor tab Script/Tests/Assertions (M3 + ikon), response
    tab Tests (hasil + log) dan Preview (visualize), Settings
    script mode + variabel global/prompt; GUI send dan CLI
    `send`/`run` menjalankan script, exit code CLI non-nol
    bila test/assertion gagal.
  - Import Postman: event prerequest/test collection/folder/
    request diterjemahkan `pm.*` -> `bru.*`, variabel
    collection (termasuk secret) ikut; export menulis event.
  - Contoh `examples/scripting-collection.json`, dokumentasi
    `docs/SCRIPTING.md`. Query di URL tidak lagi hilang bila
    query_params kosong (dynamic var di query aman).

## [0.6.0] - 2026-12-14

### Changed
- Refactor arsitektur ke pola eksplisit seperti repo Kotlin
  pengguna (DI, interface, use case, contract, service,
  repository); perilaku tidak berubah:
  - `domain/src/model/` (models, cookies, websocket, sse,
    graphql, grpc), `domain/src/contract/` (trait
    `HttpTransport`, `WebSocketTransport`, `GrpcTransport`,
    `SseTransport`, `CollectionRepository`, `HistoryRepository`,
    `EnvironmentRepository`, `CookieRepository`,
    `SettingsRepository`, `OAuthTokenRepository`),
    `domain/src/service/` (`AuthService`, `VariableService`,
    `AssertionService` + auth/ntlm/encoding/assertions/
    highlight/postman), `domain/src/usecase/`
    (`SendRequestUseCase`, `RunCollectionUseCase`,
    `ImportCollectionUseCase`, `ExportCollectionUseCase`,
    `ManageCookiesUseCase`, `ManageCollectionsUseCase`,
    `ManageEnvironmentsUseCase`, `ManageHistoryUseCase`,
    `ManageSettingsUseCase`; struct + `execute()`, contract
    diinjeksi lewat `new()`).
  - `core/src/repository/` (`JsonCollectionRepository`,
    `JsonHistoryRepository`, `JsonEnvironmentRepository`,
    `JsonCookieRepository`, `JsonSettingsRepository`,
    `JsonOAuthTokenRepository` di atas `Storage` JSON bersama),
    `core/src/transport/` (`ReqwestHttpTransport`,
    `TungsteniteWebSocketTransport`, `TonicGrpcTransport`,
    `ReqwestSseTransport`), `core/src/service/` (OAuth2, TLS,
    logging).
  - Composition root DI manual `app/src/di.rs` dan
    `pkg/cli/src/di.rs`: `AppContainer` me-wiring
    contract -> implementasi -> use case, dengan komentar
    belajar Bahasa Indonesia memetakan Hilt/Koin -> DI manual
    Rust, interface -> trait, use case -> struct + `execute()`,
    repository pattern. App dan CLI memakai use case/container
    ini untuk kirim/run/import/export/cookies/history/settings
    dan transport WebSocket/gRPC.
  - README: bagian arsitektur dengan tabel pemetaan pola
    Kotlin -> Rust, diagram dependensi, tabel modul diperbarui.
  - Alias jalur lama (`domain::models`, `domain::ports`,
    `domain::usecases`, `nyawit_core::grpc`, `HttpEngine`, ...)
    dipertahankan sebagai re-export; feature tidak berubah.

## [0.5.0] - 2026-12-14

### Changed
- UI Material 3 di atas identitas obsidian + electric cyan
  (masukan pengguna: tombol wajib berikon, komponen mirip M3):
  role warna M3 lengkap (primary/on-primary/container, secondary,
  tertiary, surface-container bertingkat, outline, error,
  inverse), state layer hover/focus/pressed, skala tipografi
  display/headline/title/body/label, radius bentuk M3.
- Sistem ikon vektor SVG inline di pkg/ui (33 ikon: send, plus,
  close, trash, folder, history, settings, save, import/export,
  play/stop, check, chevron, search, copy, download, refresh,
  plug, bolt, key, cookie, globe, code, clock, star, bookmark,
  edit, layers, terminal, palette) dirender GPUI sebagai alpha
  mask berwarna text_color, tanpa aset eksternal.
- Komponen M3 pkg/ui: tombol filled/tonal/elevated/outlined/text
  berikon, icon button, extended FAB Kirim, filter/assist chip,
  kartu elevated/filled/outlined, text field outlined/filled
  (label + supporting text + ikon leading), tab indikator,
  navigation rail + drawer, switch, checkbox, divider, badge,
  snackbar, dialog. Diterapkan di app + semua feature
  (collections, editor, response, history, environments,
  cookies, websocket, grpc); rail memfilter seksi drawer.
- Katalog docs/COMPONENTS.md; screenshot mockup diperbarui
  mengikuti M3 (mockup PIL dari token, bukan tangkapan asli).

## [0.4.0] - 2026-12-14

### Added
- WebSocket: model domain (konfigurasi, state, log), klien core
  tokio-tungstenite ws/wss dengan headers + auth subset
  (Bearer/Basic/API key/OAuth2), fitur GUI connect/kirim/ping/
  close + log, CLI `ws URL [--send PESAN] [--header ...]`.
- SSE: parser text/event-stream inkremental di domain
  (event/id/data/retry), streaming core, log GUI di panel
  response (Mulai/Berhenti), CLI `sse URL [--max-events N]`.
- GraphQL: introspection + docs explorer (cari tipe/field,
  dokumentasi per tipe) + visual query builder field root di
  tab editor, CLI `graphql URL [--introspect|--search|--query]`.
- gRPC dinamis: parser .proto di domain; core protox +
  prost-reflect + tonic (tanpa protoc) untuk unary dan
  server/client/bidi-streaming, metadata, server reflection
  v1/v1alpha; fitur GUI panel gRPC, CLI
  `grpc --proto file --method pkg.Service/Method --data JSON URL`
  (atau `--reflection`, `--list`). Contoh `examples/echo.proto`.
- Body XML dan SOAP (envelope + header SOAPAction otomatis)
  di editor dan CLI (`--xml`, `--soap`, `--soap-action`).
- Pemilih jenis request HTTP/GraphQL/WebSocket/gRPC di editor,
  tersimpan di collection; panel tab mengikuti jenisnya.

## [0.3.0] - 2026-12-14

### Added
- Auth lengkap: Inherit (collection), Digest (MD5/SHA-256),
  OAuth 1.0 HMAC-SHA1, OAuth 2.0 (client-credentials, password,
  authorization-code + implicit via URL otorisasi dan paste
  code/token, refresh otomatis, token store lokal), AWS SigV4,
  WSSE, Akamai EdgeGrid, NTLMv2 (handshake type1/type3 manual).
  Signing murni di domain dengan vektor uji; editor Auth
  men-cycle semua jenis dengan field-nya; CLI flag untuk semua.
- Auth tingkat collection (editor di sidebar, import/export
  Postman, resolusi inherit di GUI dan CLI run).
- Cookie jar: kirim/simpan otomatis per domain/path, persisten
  `~/.nyawit-api/cookies.json`, fitur GUI CRUD, CLI
  `cookies list/clear/add/delete` dan `--disable-cookies`.
- Proxy manual (http/https/socks5) + bypass + mode system,
  CA kustom PEM bundle, sertifikat klien mTLS per host
  (PEM, PEM key terenkripsi, PKCS#12 modern PBES2-AES dan legacy)
  di Settings GUI dan flag CLI.
- Redirect diikuti manual per hop agar cookie/auth benar.

## [0.2.0] - 2026-12-13

### Added
- Auth Bearer/Basic/API Key (header/query) di domain, core, editor, CLI.
- Body JSON/raw/form URL-encoded/multipart file/GraphQL.
- Tab request banyak + shortcut Ctrl+Enter/S/T/W, indikator dirty.
- Fitur History dan Environments (UI sendiri per feature).
- Import/export Postman Collection v2.1 (CLI + sidebar).
- Syntax highlighting JSON response + toggle Pretty/Raw,
  indikator validasi JSON di editor.
- Settings persisten: timeout, redirect, verifikasi TLS.
- Tab Params tersinkron dengan URL; method HEAD/OPTIONS.

## [0.1.0] - 2026-12-13

### Added
- nyawit-core: mesin HTTP async, model request/response/collection/
  environment, substitusi `{{variabel}}`, assertion, penyimpanan
  JSON local-first, riwayat.
- nyawit-cli: `send`, `run` collection + environment, `history`,
  exit code untuk CI.
- nyawit-ui: base package token tema obsidian/cyan (DESIGN.md) dan
  komponen GPUI custom.
- nyawit-app: antarmuka GPUI Sidebar -> Tabs -> Editor -> Response
  dengan status bar dan dropdown method custom.
