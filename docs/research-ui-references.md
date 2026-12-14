# Riset Referensi UI — Rebuild Nyawit API dari Nol (Desain Orisinal)

> Tujuan: fondasi keputusan untuk membangun ulang UI desktop Nyawit API
> (Rust + GPUI) sebagai **desain orisinal**, bukan klon Bruno/Postman/dll.
> Dokumen ini mengekstrak *pola terukur* dari 8 referensi, lalu memutuskan
> apa yang diadopsi, diadaptasi, dan ditolak — beserta alasannya.
>
> Tanggal riset: 2026-12-14. Metode: pencarian web + pembacaan sumber
> publik (dokumentasi, deep-dive arsitektur, design-system teardown).
> Angka piksel di bawah adalah **rentang teramati/terukur dari sumber
> publik dan konvensi produk sekelasnya**, bukan hasil pengukuran biner
> aplikasi tertutup. Di mana angka berasal dari teardown pihak ketiga,
> ia diperlakukan sebagai kisaran, bukan kebenaran mutlak.
>
> Catatan konteks: `docs/UI-STANDARDS.md` yang ada mengukur UI saat ini
> *terhadap Bruno* (target paritas visual). Dokumen riset ini adalah
> arah yang berbeda dan lebih baru: Bruno hanya satu dari delapan
> referensi, dan tidak ada satu pun referensi yang menjadi cetakan.

## 1. Prinsip penentu sebelum melihat referensi

Empat batas yang membuat "orisinal" bisa dinilai, bukan sekadar klaim:

1. **Anatomi boleh sama, bahasa visual harus beda.** Tiga pane
   (navigasi / request / response) adalah konvensi kategori — pengguna
   API client mengharapkannya, dan menyimpang darinya hanya demi beda
   akan merugikan. Yang harus orisinal: palet, tipografi, bentuk
   komponen (radius, elevasi, indikator aktif), ikonografi, bahasa
   label, dan detail interaksi.
2. **Densitas adalah fitur.** Ini alat kerja harian; setiap piksel
   chrome yang tidak perlu mencuri ruang dari URL, body, dan response.
   Target: kontrol 24–36px, bukan 40–48px ala aplikasi konsumen.
3. **Mono untuk data mesin, sans untuk chrome.** URL, header, JSON,
   status, timing selalu monospace; label/navigasi selalu sans.
   Ini pola yang disepakati semua referensi tanpa kecuali.
4. **Keyboard adalah jalur utama, bukan pelengkap.** Command palette,
   shortcut kirim/simpan, navigasi tree dan tab tanpa mouse.

## 2. Anatomi per referensi

### 2.1 Bruno (API client, Electron, local-first/Git-friendly)

- **Layout:** tiga pane — sidebar koleksi (tree folder/request) di
  kiri, editor request di tengah, response di kanan/bawah. Pane bisa
  di-resize dan di-collapse; ukuran pane disimpan per tab
  (`useTabPaneBoundaries`: `leftPaneWidth`, `topPaneHeight` per tab).
- **Komponen kunci:** `AppTitleBar` (chrome kustom Electron),
  `Sidebar` (tree + drag-drop reorder + context menu rename/delete/
  clone), `RequestTabs` (tab request, drag-drop reorder),
  `RequestTabPanel` (editor + response, resize/collapse),
  `QueryUrl` (URL bar per protokol), `HttpRequestPane` (sub-tab
  Params/Headers/Auth/Body/Script/Tests/Docs), `ResponsePane`
  (preview JSON/HTML/image/raw, searchable).
- **Editor:** CodeMirror 5; `SingleLineEditor` khusus URL agar
  variabel `{{...}}` bisa di-highlight inline.
- **Karakter:** bersih, minim dekorasi, "developer efficiency over
  aesthetic flourishes". Environment switcher satu klik. File `.bru`
  plain-text — UI adalah cerminan folder di disk.
- **Yang khas:** kesederhanaan radikal; tidak ada dashboard, tidak
  ada akun. Kelemahan untuk ditiru mentah: bahasa visualnya sangat
  netral-abu sehingga mudah terbaca sebagai "tiruan" bila tokennya
  disalin persis (yang terjadi pada iterasi Nyawit sebelumnya).

### 2.2 Insomnia (API client, Kong, Electron)

- **Layout:** mirip editor kode — daftar request/koleksi kiri,
  request builder tengah, response kanan/bawah. Versi 13 (2026)
  pindah ke **tree sidebar** + sidebar focus mode.
- **Request pane:** `RequestUrlBar` = `MethodSelector` + `OneLineEditor`
  template-aware + tombol Send; sub-tab Params/Body/Auth/Headers/
  Scripts/Docs di bawahnya. Pane memakai `react-resizable-panels`.
- **Response pane:** `StatusTag`/`TimeTag`/`SizeTag` sebagai chip
  metrik, lalu viewer Body/Headers/Cookies/**Timeline** (rinci DNS/
  TCP/TLS/server — dianggap "debugging goldmine"). Ada proteksi
  payload raksasa (`LARGE_RESPONSE_MB`/`HUGE_RESPONSE_MB`).
- **Detail yang bagus:** **indikator dot/count pada sub-tab**
  (Auth/Headers/Scripts/Body) untuk menunjukkan tab mana yang berisi
  data tanpa harus membukanya; empty state khusus per konteks.
- **Sistem komponen:** tombol themed dengan ukuran xs/small/medium/
  default dan varian outlined/contained/text × tema
  default/info/success/notice/warning/danger; komponen dibangun di
  atas React Aria + Tailwind (aksesibilitas dari fondasi).
- **Karakter:** lebih padat dan "polished but dense"; risiko clutter
  naik seiring fitur (mock, design, MCP, Konnect sync).

### 2.3 Yaak (API client, Rust + Tauri, local-first)

- **Layout:** request list kiri, editor tengah, response kanan —
  anatomi yang sama, eksekusi paling ramping. Diposisikan eksplisit
  melawan bloat: "No cloud platform, no dashboard, no AI sidebar."
- **Data:** tiap request/folder/environment = satu file YAML di repo
  Git (paling dekat dengan model Nyawit `*.nyawit.yaml`); ada Git UI
  bawaan (branch/commit/diff), CLI yang sinkron dua arah dengan app.
- **Interaksi khas:** chaining request **tanpa scripting** —
  referensi nilai response sebelumnya langsung di parameter.
  Inspeksi redirect/header per hop.
- **Performa sebagai desain:** rilis 2026.6 menyorot typing, scroll
  sidebar, dan switch request pada workspace 3.286 request/1.255
  folder — bukti bahwa virtualisasi tree adalah kebutuhan nyata,
  bukan optimasi prematur.
- **Karakter:** "clean and much nicer than bloated alternatives",
  gorgeous tapi fokus. Relevansi tertinggi untuk Nyawit: sama-sama
  Rust, local-first, YAML, tanpa akun.

### 2.4 Hoppscotch (API client, web-first, Vue 3 + Tauri desktop)

- **Layout:** topbar (search, workspace selector, login), menu
  platform di tepi, sidebar kontekstual (collections/history),
  main panel request+response, **footer status bar** (toggle sidebar,
  fullscreen, help).
- **Karakter:** paling minimal dan paling cepat "time to first
  request" (~5 detik: buka, ketik URL, Send). URL bar di atas,
  method selector, tab headers/body di bawah, response di kanan.
- **Sistem tema:** kombinasi background/foreground/**accent**
  terpisah (System/Light/Dark/Black × 9 warna aksen) + Zen mode
  distraction-free. Ini model theming paling fleksibel di kategori.
- **Keyboard:** Ctrl+Enter kirim, Ctrl+S simpan, command palette
  untuk sisanya.
- **Editor:** CodeMirror 6 (+ Monaco untuk sebagian permukaan).
- **Kelemahan untuk desktop:** web-first terasa pada detail —
  densitas dan affordance desktop (context menu kaya, drag-drop
  tree, multi-window) bukan prioritasnya.

### 2.5 Postman (API client, incumbent, Electron/web)

- **Layout:** top bar (workspace switcher, search, settings), sidebar
  kiri bertab (Collections/Environments/History, plus APIs/Mocks/
  Monitors/Flows), tab bar request, request builder, response di
  bawah, bottom bar (Console/Runner).
- **URL bar:** method dropdown + URL monospace + Send oranye
  (`#FF6C37`) — satu-satunya warna brand yang berteriak.
- **Sistem warna method (tanda tangan Postman):** GET hijau, POST
  kuning, PUT biru, PATCH ungu, DELETE merah, HEAD/OPTIONS abu —
  konsisten di URL bar, baris koleksi, dan history. Status chip:
  2xx hijau, 3xx biru, 4xx kuning, 5xx merah.
- **Tipografi:** sans (Inter-like) untuk chrome, mono kuat
  (JetBrains Mono-like) untuk semua data mesin; response JSON di
  permukaan lebih gelap (`#161616` di atas canvas `#1A1A1A`).
- **Response:** Body (Pretty/Raw/Preview), Cookies, Headers,
  Test Results; status + time + size selalu terlihat.
- **Karakter:** paling lengkap, paling berat. Sidebar bertab dan
  permukaan platform (mock/monitor/flow) adalah sumber bloat yang
  justru ditolak Bruno/Yaak — dan alasan pengguna pindah.

### 2.6 Zed (editor kode, Rust + GPUI — kerabat teknologi Nyawit)

- **Layout:** workspace = title bar, center pane group (tab editor/
  terminal dalam split), tiga dock (kiri: Project/Outline panel;
  kanan: Git/Agent; bawah: Terminal/Debug), status bar. Panel
  di-resize, di-toggle, state dipersist.
- **Densitas terukur (dari layout turunan/teardown):** title bar
  ~32px, tab strip ~34px (tab flat, border kanan 1px, tab aktif =
  warna background editor, inaktif = chrome + teks muted, tombol
  `+` 24px), status bar ~28px, sidebar default ~300px
  (min ~44, max ~560), panel kanan ~320px, tombol ikon 22–24px
  dengan ikon 16px.
- **Tipografi:** UI font sistem (`.SystemUIFont`/SF Pro) default
  16px yang bisa diskalakan, buffer font 15px, line-height
  comfortable 1.618 / standard 1.3; semua ukuran berbasis rem
  (base 16px) sehingga zoom UI konsisten. Situs/marketing memakai
  IBM Plex Serif + iA Writer + Zed Mono, tapi **app-nya sendiri
  netral-sistem** — pelajaran: identitas brand tidak harus
  mengorbankan keterbacaan chrome.
- **Warna:** satu aksen jenuh (biru elektrik `#004edb`/`#2b7fff`)
  untuk aksi primer; sisanya abu netral + hairline 1px. Radius
  kecil (2–6px). Pane aktif ditandai border inset, pane inaktif
  bisa diredupkan (opacity).
- **Komponen GPUI:** `Tab`/`TabBar`, `ListItem`, `TreeViewItem`,
  `PopoverMenu`, `RightClickMenu`, `Modal`, `Tooltip`, `Switch`,
  `DynamicSpacing` mengikuti `UiDensity`, `ElevationIndex` untuk
  shadow/background tombol. Ini kosakata yang langsung relevan
  karena Nyawit juga GPUI.

### 2.7 Linear (issue tracker — referensi craft/densitas SaaS)

- **Warna:** dark-native, bukan dark-mode tempelan. Canvas
  `#08090a`, surface-1 `#0f1011`, surface-2 `#141516`, panel
  `#1c1c1f`; teks tiga tingkat `#f7f8f8` / `#8a8f98` / `#62666d`;
  border hairline `#23252a` atau putih 5–8% opacity. Satu aksen
  indigo `#5e6ad2` (bg) / `#7170ff` (interaktif) / `#828fff`
  (hover), dipakai hemat hanya untuk CTA/active/brand. Warna
  sinyal (status) dikurung di dalam konten, tidak bocor ke chrome.
- **Tipografi:** Inter Variable satu keluarga (fitur `cv01`+`ss03`),
  bobot khas **510** untuk penekanan halus (antara regular dan
  medium), 590 untuk judul kartu; tracking negatif agresif di
  ukuran display (−2.2%), normal di body. Mono pendamping
  (Berkeley Mono) untuk label teknis.
- **Densitas:** hierarki lewat gradasi luminansi/opacity, bukan
  lewat kotak dan bayangan. Tombol kecil (~28px), sidebar ramping
  dengan item 13px-an, keyboard-first (command menu Cmd+K,
  shortcut satu huruf).
- **Pelajaran:** rasa "presisi" datang dari konsistensi token dan
  pengekangan warna, bukan dari dekorasi. Tapi canvas nyaris hitam
  `#08090a` untuk alat yang menampilkan JSON berjam-jam berisiko
  melelahkan dan menyulitkan tema terang yang setara.

### 2.8 Raycast (launcher — referensi command palette & list)

- **Model interaksi:** satu jendela melayang, keyboard-first:
  invoke → ketik 3 karakter → Enter. **Progressive disclosure dua
  tingkat:** Enter = aksi primer paling mungkin; Cmd+K = action
  panel sekunder (semua aksi lain + badge shortcut). Ini pola menu
  paling bersih untuk aplikasi padat aksi.
- **List:** tinggi baris tetap (prediktabilitas layout, nol reflow),
  hierarki tiga tingkat dalam satu baris — label primer dominan,
  metadata sekunder surut (ukuran/opacity), badge shortcut mono di
  tepi. Fuzzy search lokal <2ms, budget frame 16ms.
- **Warna/bentuk:** near-black `#0a0a0a`, surface `#141414`, satu
  aksen coral-red dengan glow; radius palette 14px (mengikuti
  chrome OS), keycap radius 6px, spacing token 4/8/16/24/48.
  Inter untuk UI, JetBrains Mono 13px untuk shortcut/nama teknis.
- **Pelajaran:** palette bukan fitur tambahan melainkan *sistem
  navigasi utama*; empty/loading state tidak boleh menggeser
  layout; setiap aksi yang bisa diklik harus bisa dicapai keyboard
  dan menampilkan shortcut-nya.

## 3. Pola terukur lintas referensi

### 3.1 Layout anatomy (konsensus)

```
┌ Title bar / top bar (32–40) ───────────────────────────────┐
│ Sidebar/tree      │ Tab bar request (32–36)                │
│ 240–320, resize,  ├────────────────────────────────────────┤
│ collapse penuh    │ URL bar satu grup (32–36)              │
│                   │ Sub-tab request (28–32)                │
│                   │ Editor request  ┐ split resize         │
│                   │ Response        ┘ (bawah atau kanan)   │
├ Status bar (24–28): env, branch, panel toggles, notifikasi ┤
└────────────────────────────────────────────────────────────┘
```

- Sidebar: default 240–320px, min ±180 (atau collapse 0/44),
  max ±480–560, splitter 1px dengan area tangkap 6–8px.
- Response: di bawah (Postman, Insomnia lama) vs kanan
  (Bruno/Yaak/Hoppscotch pada layar lebar). Konsensus modern:
  **bisa dipilih pengguna** (split horizontal/vertikal), rasio
  default editor:response ±55:45, dipersist per tab/workspace.
- Status bar bawah 24–28px adalah rumah alami untuk: environment
  aktif, status Git, toggle panel, indikator koneksi/loading.
  Hoppscotch dan Zed membuktikan ini; Bruno menaruh env di atas.

### 3.2 Densitas (tinggi kontrol, px)

| Elemen | Rentang teramati | Titik manis desktop |
|---|---|---|
| Title bar | 32–40 | 36 |
| Tab bar request | 32–36 | 34 |
| URL bar (satu grup) | 32–36 | 34 |
| Sub-tab (Params/Headers/…) | 28–32 | 30 |
| Button primer/sekunder | 28–32 | 28 |
| Button kecil / chip | 20–24 | 24 |
| Icon-button | 22–28 (ikon 14–16) | 24 |
| Input / select | 28–32 (compact 24) | 30 |
| Baris tree sidebar | 24–28 | 26 |
| Baris tabel key-value | 30–36 | 32 |
| Menu item | 26–30 | 28 |
| Baris list palette | 36–44 (dua tingkat info) | 40 |
| Status bar | 24–28 | 26 |
| Badge count | 16–18 | 16 |
| Checkbox / switch | 14–16 / 32×18–36×20 | 16 / 34×20 |

Aturan turunan: grid spacing 4px (langkah 2/4/6/8/12/16/24),
padding panel 8–12, gap antar kontrol 6–8, radius kecil
4–8 (kontrol 6, panel/menu 8, dialog 10–12), border selalu 1px,
fokus tidak pernah menggeser layout (ring di atas border cadangan).

### 3.3 Tipografi

- **UI sans 12–13px** untuk chrome padat (13 = base, 12 = sekunder,
  11 = caption/badge), judul permukaan 14–16, tidak ada teks UI
  di atas 18 kecuali empty state/onboarding.
- **Mono 12–13px** untuk URL/header/JSON/status/timing; line-height
  editor 1.45–1.6, chrome 1.3–1.4.
- Bobot: 400 body, 500 label/penekanan, 600 judul kecil/aktif.
  Linear menunjukkan bobot menengah (510) terasa lebih "presisi"
  daripada lompat 400→600; dengan font variabel ini murah.
- Keluarga: Inter (Bruno, Linear, Raycast, Postman-like) adalah
  standar de facto; mono: JetBrains Mono / Fira Code / Berkeley
  Mono. Memakai Inter bukan klon — ia infrastruktur. Identitas
  dibangun dari palet/bentuk, bukan memaksakan font eksotis yang
  mengorbankan keterbacaan 12px.

### 3.4 Sistem warna

- **Netral dulu, aksen satu.** Semua referensi matang memakai
  ramp abu 4–6 tingkat (bg → surface → surface-raised → hover →
  selected) + teks 3 tingkat (primer/sekunder/tersier) + hairline
  border. Satu hue aksen untuk aksi primer/fokus/aktif.
- **Warna semantik terpisah dari aksen:** method HTTP dan status
  code punya hue sendiri yang konsisten di semua permukaan
  (pelajaran Postman), tapi versi pastel/desaturasi (Bruno)
  lebih tahan dilihat lama daripada versi jenuh penuh.
- **Selected ≠ pill bertint.** Bruno/Linear/Zed memilih selected =
  satu langkah lebih terang dari hover (flat), bukan kapsul warna
  aksen. Ini yang membuat tree padat tetap tenang.
- **Tema terang harus satu bahasa komponen** dengan tema gelap
  (kegagalan tercatat di UI Nyawit saat ini): token yang sama,
  nilai ramp dibalik, kontras teks sekunder ≥4.5:1 di kedua tema.
- Model Hoppscotch (bg/fg/accent terpisah) bagus untuk kustomisasi,
  tapi untuk v1 cukup: 2 tema kurasi (gelap/terang) + pilihan
  aksen terbatas bila arsitektur token sudah siap.

### 3.5 State komponen (kontrak minimum)

Setiap elemen interaktif wajib punya: default, hover (satu langkah
luminansi), pressed/active, **focus-visible** (ring 1–2px aksen,
hanya untuk navigasi keyboard), disabled (opacity ±0.45, tanpa
hover, kursor default, keluar dari urutan Tab), selected (flat
lebih terang), dan untuk icon-button: tooltip + shortcut bila ada.
Hit target minimum 24px (pengecualian sadar: close tab, checkbox —
catat sebagai utang aksesibilitas, bukan diam-diam).

### 3.6 Sidebar / tree

- Indentasi 12–16px per level + garis panduan vertikal halus
  (Zed) untuk tree dalam; chevron hanya pada folder; method
  request sebagai **teks mono berwarna** lebar tetap (±44–52px),
  bukan chip — lebih ramping dan sejajar rapi.
- Aksi per baris muncul saat hover (menu ⋯, tambah), context menu
  klik-kanan lengkap (rename inline, duplikat, hapus, ekspor),
  drag-drop reorder + pindah folder, pencarian/filter di kepala
  sidebar, virtualisasi untuk ribuan request (pelajaran Yaak).
- Kepala sidebar: pemilih workspace/koleksi + tombol tambah +
  impor; kaki sidebar atau status bar: environment aktif.

### 3.7 Tab

- Tab request ala editor (Zed/Bruno): flat, menyatu dengan pane
  aktif, min ±90 max ±200, label = nama request (method sebagai
  dot/teks kecil), indikator dirty (dot menggantikan close saat
  hover), close selalu memesan slot agar tidak bergeser, drag
  reorder, overflow → menu daftar tab, klik tengah menutup,
  Ctrl+Tab/Ctrl+W/Ctrl+T standar.
- Sub-tab request (Params/Headers/Body/Auth/Vars/Script/Tests/
  Docs): teks 12–13px, indikator aktif tegas (underline 2px aksen
  *atau* chip terisi — pilih satu, konsisten), **dot/count bila
  berisi data** (Insomnia), urutan mengikuti konvensi kategori
  agar memori otot pengguna Postman/Bruno tidak dilawan.

### 3.8 URL bar

- **Satu grup menyatu** setinggi 34px: [method selector | URL
  editor satu baris | aksi kirim]. Method selector lebar tetap,
  teks mono berwarna method, dropdown berisi method + deskripsi
  singkat. URL editor: highlight `{{variabel}}` inline dengan
  warna + tooltip nilai ter-resolve, placeholder yang mengajarkan
  (contoh URL), paste cURL terdeteksi → tawarkan impor.
- Tombol Send: satu-satunya tombol terisi aksen di layar utama,
  label + shortcut (Ctrl+Enter) terlihat di tooltip; saat loading
  berubah jadi Cancel tanpa mengubah lebar.
- Di bawah/kanan URL bar: pemilih environment yang selalu terlihat
  (kesalahan kirim ke production adalah kegagalan UX, bukan user).

### 3.9 Response pane

- Kepala ringkas satu baris: status chip berwarna semantik
  (`200 OK`), waktu, ukuran, lalu aksi ikon (copy, download,
  cari, wrap, format) di kanan. Tab: Body/Headers/Cookies/Tests/
  Timeline. Body: Pretty (syntax highlight + fold + pencarian
  JSONPath), Raw, Preview (HTML/image). Timeline per fase
  (DNS/TCP/TLS/TTFB/total) ala Insomnia untuk debugging.
- Empty state mengajarkan (shortcut kirim, contoh), state loading
  tidak menggeser layout, error jaringan ditampilkan sebagai
  response kelas satu (bukan toast yang hilang), payload raksasa
  dipotong dengan pemberitahuan + opsi unduh (Insomnia).

### 3.10 Settings & menu

- Settings: halaman/modal besar dua kolom (nav seksi kiri 180–220,
  konten kanan maks ±720), pencarian settings, perubahan langsung
  berlaku (tanpa tombol Simpan global; pengecualian: form yang
  butuh validasi), tiap baris = label + deskripsi satu baris +
  kontrol kanan. Zed menambahkan: settings sebagai file yang bisa
  diedit + editor visual di atasnya — cocok untuk Nyawit yang
  YAML-first (settings YAML + UI di atasnya).
- Menu: item 28px, ikon 14–16 + label + shortcut mono di kanan,
  pemisah hairline, submenu dengan chevron, panel radius 8 +
  border 1px + shadow lembut satu tingkat. Context menu dan
  action panel (Raycast Cmd+K) memakai komponen menu yang sama.

## 4. Tabel perbandingan

| Aspek | Bruno | Insomnia | Yaak | Hoppscotch | Postman | Zed | Linear | Raycast |
|---|---|---|---|---|---|---|---|---|
| Kategori | API client | API client | API client | API client web | API client platform | Editor | Issue tracker | Launcher |
| Stack | Electron | Electron | Rust+Tauri | Vue+Tauri | Electron | Rust+GPUI | Web | Native mac |
| Layout | 3 pane, resize per tab | Tree + builder + response | List + editor + response | Topbar+menu+sidebar+main+footer | Sidebar bertab + builder + response bawah | Dock kiri/kanan/bawah + pane group | Sidebar + konten + detail | Satu jendela palette |
| Densitas | Rapat, tenang | Padat, polished | Rapat, ramping | Ringan, lapang | Padat, ramai | Rapat, presisi | Rapat, luminansi | Padat terkendali |
| Warna | Abu netral, aksen amber | Netral + tema semantik | Netral bersih | bg/fg/accent bebas | Abu gelap + oranye brand | Abu + 1 biru elektrik | Nyaris hitam + indigo | Near-black + coral |
| Tipografi | Inter + Fira Code | Sans + mono | Sans + mono | Sans + mono | Inter-like + JetBrains-like | Sistem + mono | Inter Variable 510 | Inter + JetBrains Mono |
| Method color | Pastel, teks polos | Berwarna | Berwarna | Berwarna | Jenuh, sistematis | — | — | — |
| Sidebar | Tree koleksi, drag-drop | Tree (v13), focus mode | List/tree, virtualisasi | Kontekstual | Bertab (Collections/Env/History) | Project panel + indent guide | Nav 13px, keyboard | List hasil fuzzy |
| Tab | Folder-tab, drag reorder | Multi-tab | Tab request | Tab platform | Tab request + dirty dot | Flat editor tab 34px | Tab issue | — |
| URL bar | Grup menyatu, variabel highlight | Method+OneLineEditor template | Grup menyatu | Bar atas sederhana | Method+URL+Send oranye | — | — | Input palette |
| Response | Preview multi-format, search | Status/Time/Size tag + Timeline | Inspeksi per redirect | Raw/preview | Pretty/Raw/Preview + Tests | Panel bawah (terminal/debug) | — | — |
| Keyboard | Baik | Baik | Baik | Palette + Ctrl+Enter | Baik | Sangat baik (modal opsional) | Cmd+K, 1 huruf | Inti produk |
| Settings | Sederhana | Per workspace/project | Sederhana | Tema kaya | Banyak, tersebar | File + editor visual, searchable | Rapi, searchable | Per extension |
| Kekuatan utama | Kesederhanaan, Git-friendly | Timeline, indikator tab, komponen a11y | Local-first YAML, performa, tanpa bloat | Time-to-first-request, theming | Kelengkapan, sistem method/status | Densitas GPUI, dock, token rem | Craft token, pengekangan warna | Palette, progressive disclosure |
| Kelemahan | Visual terlalu generik | Clutter fitur platform | Ekosistem muda | Rasa web di desktop | Bloat, akun/cloud | Bukan API client | Terlalu gelap untuk JSON lama | Bukan aplikasi dokumen |

## 5. Keputusan: adopsi / adaptasi / tolak

### 5.1 Adopsi (ambil apa adanya sebagai pola)

| Pola | Dari | Alasan |
|---|---|---|
| Anatomi 3 pane + tab request + sub-tab + response | Semua API client | Konvensi kategori; melawan = membingungkan pengguna |
| Mono untuk data mesin, sans untuk chrome | Semua | Keterbacaan URL/JSON; pemisahan visual data vs label |
| URL bar satu grup 34px + Send aksen tunggal | Bruno/Yaak/Postman | Fokus visual tunggal; target kirim tidak pernah dicari |
| Highlight `{{variabel}}` inline + tooltip nilai | Bruno/Insomnia | Mencegah salah environment/variabel kosong |
| Dot/count pada sub-tab berisi data | Insomnia | Status request terbaca tanpa membuka tiap tab |
| Status/Time/Size selalu terlihat + Timeline fase | Insomnia/Postman | Debugging performa tanpa alat lain |
| Tree: method teks mono lebar tetap, hover actions, context menu, rename inline, virtualisasi | Bruno/Yaak/Zed | Skala ribuan request; baris tetap ramping |
| Tab flat ala editor, slot close tetap, dirty dot, drag reorder | Zed/Bruno | Memori otot editor; nol layout shift |
| Command palette sebagai navigasi utama + action panel Cmd+K | Raycast/Linear | Semua aksi tercapai keyboard; menu tidak perlu gemuk |
| Status bar 26px: env, Git, toggle panel | Zed/Hoppscotch | Info global selalu terlihat, tidak mencuri ruang editor |
| Settings searchable, berlaku langsung, file YAML di bawah UI | Zed | Cocok dengan YAML-first Nyawit; bisa di-Git-kan |
| Token densitas rem/zoom konsisten, spacing grid 4 | Zed | Zoom UI tidak merusak kesejajaran |
| Empty/loading/error tanpa layout shift; error jaringan = response kelas satu | Raycast/Insomnia | Rasa presisi; kegagalan tidak hilang sebagai toast |

### 5.2 Adaptasi (ambil idenya, bentuknya milik Nyawit)

| Pola | Adaptasi Nyawit | Alasan |
|---|---|---|
| Ramp netral + 1 aksen (Linear/Zed) | Ramp abu-hangat sendiri + aksen khas Nyawit (mis. hijau sawit teredam / cyan yang sudah jadi identitas) dipakai hemat: Send, fokus, aktif | Identitas orisinal tanpa mengorbankan ketenangan; bukan amber Bruno, bukan oranye Postman, bukan indigo Linear |
| Warna method (Postman sistematis, Bruno pastel) | Hue sendiri versi pastel-desaturasi, konsisten di tree/tab/URL/history; PUT≠PATCH dibedakan halus | Sistematis seperti Postman, tahan lama seperti Bruno, tidak menyalin peta warna siapa pun persis |
| Indikator sub-tab aktif | Pilih **underline 2px aksen** (bukan chip abu Bruno) + dot/count Insomnia | Pembeda visual paling sering terlihat; underline lebih ringan untuk 8 sub-tab |
| Split response bawah/kanan | Pengguna memilih; default kanan di ≥1440px, bawah di bawahnya; rasio dipersist per workspace (bukan per tab) | Layar lebar modern; per-tab terasa tidak konsisten |
| Theming Hoppscotch (bg/fg/accent) | V1: gelap+terang satu bahasa komponen; arsitektur token siap aksen pilihan, UI pilihan aksen menyusul | Tema terang setara lebih penting daripada 9 aksen |
| Bobot 510 Linear | Inter Variable bila GPUI mendukung bobot variabel; jika tidak, 500 untuk penekanan | Rasa presisi tanpa font eksotis |
| Chaining tanpa script (Yaak) | Referensi response `{{last.response...}}` sebagai pelengkap script, bukan pengganti | Nyawit sudah punya scripting; chaining menutup kasus sederhana |
| Git UI bawaan (Yaak) | Status branch + dirty di status bar; diff/commit tetap di alat Git pengguna untuk v1 | Nilai local-first tanpa membangun Git client |
| Palette 720×420 Raycast | Palette Nyawit ±640 lebar, baris 40, grup: Request/Environment/Aksi; footer hint shortcut | Proporsional untuk jendela desktop, bukan launcher OS |
| Radius Linear/Raycast lembut | Kontrol 6, menu/panel 8, dialog 12 — tidak selembut Raycast 14, tidak setajam Zed 2–4 | Titik tengah: modern tapi alat kerja |

### 5.3 Tolak (dengan alasan)

| Pola | Dari | Alasan menolak |
|---|---|---|
| Menyalin token persis satu produk (palet/ukuran Bruno) | Iterasi Nyawit sebelumnya | Hasilnya terbaca klon; juga mengunci keputusan ke selera produk lain |
| Sidebar bertab platform + permukaan Mock/Monitor/Flow | Postman | Bloat yang membuat pengguna pindah ke Bruno/Yaak; di luar misi local-first |
| Dashboard/akun/cloud sebagai pintu masuk | Postman/Insomnia (Konnect) | Nyawit local-first tanpa akun; layar pertama = request terakhir |
| Canvas nyaris hitam `#08090a` | Linear | Melelahkan untuk JSON berjam-jam; tema terang jadi warga kelas dua |
| Glow/gradien dekoratif, radius besar | Raycast (marketing) | Alat kerja harian; dekorasi menggerus densitas dan performa GPUI |
| Densitas konsumen 40–48px | Aplikasi umum | Mencuri ruang editor/response; semua referensi pro di 24–36px |
| Chip method berwarna penuh di tree | Sebagian client | Berisik pada ratusan baris; teks mono berwarna lebih tenang |
| Tombol Simpan global di Settings | Pola lama | Perubahan langsung + undo lebih sedikit kejutan; file YAML tetap sumber kebenaran |
| AI sidebar sebagai permukaan utama | Tren kategori | Yaak membuktikan ketiadaannya adalah fitur; AI bila ada = aksi palette, bukan panel permanen |
| Font display/serif untuk chrome | Marketing Zed | Identitas tidak boleh mengorbankan keterbacaan 12–13px |

## 6. Spesifikasi awal turunan (untuk fase desain berikutnya)

Angka awal yang siap diuji dalam mockup/prototipe GPUI — bukan
keputusan final, melainkan titik mulai yang beralasan:

- **Geometri:** title bar 36, tab bar 34, URL bar 34, sub-tab 30,
  status bar 26; sidebar default 272 (min 200, maks 440, collapse
  penuh); split editor:response 55:45; tree row 26; KV row 32;
  menu item 28; button 28/24; icon-button 24 (ikon 15); input 30;
  badge 16; radius 6/8/12; border 1; spacing grid 4.
- **Tipografi:** Inter 13 base / 12 sekunder / 11 caption;
  JetBrains Mono 12.5–13 untuk data; bobot 400/500/600;
  line-height chrome 1.35, editor 1.55.
- **Warna gelap (arah, bukan salinan):** bg ±`#191b1e`, surface
  ±`#202329`, raised ±`#262a31`, hover satu langkah, selected dua
  langkah; teks `#e6e8eb` / `#a7adb6` / `#7c838e`; hairline
  putih 7–10%; aksen tunggal Nyawit untuk Send/fokus/aktif;
  method/status pastel semantik terpisah. Tema terang: ramp
  dibalik dengan bahasa komponen identik, kontras sekunder ≥4.5:1.
  (Nilai final wajib diuji kontras + tangkapan layar, bukan
  diwarisi dari dokumen ini.)
- **Interaksi:** Ctrl+Enter kirim/batal, Ctrl+S simpan, Ctrl+K
  palette, Ctrl+P buka request, Ctrl+Tab/W/T tab, F2 rename,
  Delete dengan konfirmasi/undo, navigasi tree panah + Enter,
  semua aksi menu menampilkan shortcut.
- **Verifikasi:** setiap permukaan diuji tangkapan layar gelap+
  terang pada 1280/1440/1920, tree 3.000 request (virtualisasi),
  response 10MB (potong+beri tahu), zoom 90/100/110%, dan audit
  state komponen (hover/pressed/focus/disabled/selected) per
  kontrak §3.5.

## 7. Sumber

- Bruno — arsitektur UI: https://deepwiki.com/usebruno/bruno/7-user-interface-components
- Bruno — panduan/review: https://leantest.io/blog/beginner-guide-bruno-git-friendly-api-client-taking-on-postman · https://toolhunt.cc/2026/10/bruno-api-client-review-the-git-friendly-postman-alternative-tested/
- Insomnia — komponen request/response: https://deepwiki.com/Kong/insomnia/3.1-request-ui-components
- Insomnia — fitur & changelog UI: https://devhunt.org/blog/insomnia-rest-client-best-practices · https://api7.ai/learning-center/api-101/insomnia-rest-client-for-debugging
- Yaak — situs & posisi produk: https://yaak.app/ · https://yaak.app/about
- Hoppscotch — anatomi UI: https://docs.hoppscotch.io/documentation/getting-started/clients
- Hoppscotch — perbandingan & theming: https://www.devtoolreviews.com/reviews/postman-vs-insomnia-vs-hoppscotch
- Postman — tur antarmuka: https://codingwithsonu.com/postman/postman-installing-postman.php · https://tutorialscenter.com/postman-api-testing/install-and-tour-postman
- Postman — sistem warna/tipografi (teardown): https://www.aiwebstyle.com/styles/postman.html
- Zed — workspace/dock/panel: https://deepwiki.com/zed-industries/zed/3.1-workspace
- Zed — settings font/panel: https://zed.dev/docs/reference/all-settings
- Zed — layout terukur turunan: https://raw.githubusercontent.com/dantech99/herdr-zed-layout/main/RECIPE.md
- Linear — design system teardown: https://superdesign.dev/design-systems/linear · https://tastekit.dev/gallery/apps/linear
- Raycast — design language & palette: https://designbycurio.com/learn/raycast-2024 · https://builtux.com/raycast-command-bar-ux-keyboard-first-navigation-2026/ · https://biscuitwebsite.com/skill?slug=raycast
