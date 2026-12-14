# Review Lengkap Tampilan & Fitur — Nyawit API v2 (`2.0.0-alpha.1`)

Tanggal review: 2026-12-14  
Binary yang diuji: `C:/Users/ringga/AppData/Local/nyawit-dev/target/debug/nyawit-api.exe` (Windows, DPI 125% / `1718×1122` fisik dari `1360×860` logis, serta uji jendela minimum `880×540`).  
Tujuan dokumen: mencatat hasil inspeksi visual seluruh halaman/state beserta galat dan kekurangan UI/fitur untuk diperbaiki pada iterasi berikutnya (tanpa mengubah kode pada review ini).

---

## Ringkasan Eksekutif

Secara visual, palet warna **Hutan Malam** sudah konsisten dan rapi, serta alur dasar kirim request HTTP (`Kirim` -> response `200 OK` maupun error jaringan) kini berjalan normal tanpa crash `0xc0000409`. Namun secara fungsional dan tata letak, lapisan UI v2 (`app` + `ui`) masih berupa kerangka awal dengan **beberapa cacat UI kritis** yang terlihat langsung di screenshot:

1. **Custom window & drag jendela belum ada** — titlebar bawaan Windows tampil ganda di atas `title_bar` aplikasi, ikon aplikasi masih kotak putih kosong, dan `title_bar` aplikasi tidak bisa di-drag.
2. **Body editor multi-baris rusak** — `TextField` terkunci tinggi 1 baris (`30px`) sehingga JSON multi-baris terpotong atas-bawah dan bertabrakan dengan chip variabel.
3. **Semua dropdown/menu overlay salah posisi** — selalu muncul di pojok kiri atas (`top: 42, left: 8`) meski tombol pemicu berada di URL bar atau di kanan sidebar, disertai tooltip yang tetap melayang di atas overlay.
4. **Cacat komponen berulang** — `EmptyState::new` terbalik argumen (judul tampil raksasa 36px), chevron folder ganda (`▸ ▸` / `▾ ▸`), border aktif `Tab` menggambar 4 sisi, `Badge` Auth & `Chip` Settings melebar penuh 100%.
5. **Fitur halaman banyak yang belum diimplementasikan** — dialog Pengaturan (`Umum` vs `Jaringan` identik/kosong), tab `Auth`/`Docs`/`Body` belum punya editor nyata, panel Response hanya teks mentah tinggi tetap `260px` tanpa sub-tab/highlighter, `TextField` belum mendukung Copy/Paste (`Ctrl+C`/`Ctrl+V`) dan klik-posisi kursor.

---

## Daftar Screenshot yang Diambil

Semua tangkapan layar asli aplikasi disimpan di `docs/screenshots/`:

| File | Halaman / State yang Ditangkap |
|---|---|
| `docs/screenshots/01-initial-empty-workbench.png` | Kondisi awal saat buka app (koleksi terbuka, workbench kosong) |
| `docs/screenshots/02-new-tab-params.png` | Tab baru (`Ctrl+T`), URL bar, sub-tab `Params`, response kosong |
| `docs/screenshots/03-editor-headers.png` | Sub-tab editor `Headers` |
| `docs/screenshots/04-editor-body-variables.png` | Sub-tab `Body` pada request JSON multi-baris + sorotan `{{base_url}}` & `{{tidak_ada}}` |
| `docs/screenshots/05-editor-auth.png` | Sub-tab editor `Auth` |
| `docs/screenshots/06-editor-docs.png` | Sub-tab editor `Docs` |
| `docs/screenshots/07-response-200-ok.png` | Response `200 OK` JSON + metrik di panel response & status bar |
| `docs/screenshots/08a-sending-loading.png` | State loading saat request sedang dikirim (`Mengirim…`) |
| `docs/screenshots/08-response-error.png` | State error jaringan (`Gagal: gagal mengirim request...`) |
| `docs/screenshots/09-sidebar-env.png` | Sidebar tab `Env` dengan `Local.env` aktif & daftar variabel |
| `docs/screenshots/10-sidebar-history.png` | Sidebar tab `Riwayat` |
| `docs/screenshots/11-overlay-workspace-menu.png` | Overlay menu Workspace (`Utama ▾`) |
| `docs/screenshots/12-overlay-method-menu.png` | Overlay menu Metode HTTP (`GET ▾`) |
| `docs/screenshots/13-overlay-prompt-dialog.png` | Modal dialog input (`+ Koleksi` -> `Koleksi baru`) |
| `docs/screenshots/14-overlay-settings-dialog.png` | Modal dialog `Pengaturan` (`⚙`) |
| `docs/screenshots/15-sidebar-collapsed.png` | Sidebar diciutkan (`Ctrl+B`) |
| `docs/screenshots/16-narrow-880x540.png` | Jendela diperkecil ke ukuran minimum `880×540` |
| `docs/screenshots/17-collection-request-opened.png` | Membuka folder `01-Auth` dan request `POST Register` dari `Toko Apps API` |
| `docs/screenshots/18-overlay-env-menu.png` | Overlay menu `Local.env` di sisi kanan URL bar |
| `docs/screenshots/19-overlay-entity-menu.png` | Overlay menu konteks `⋯` pada koleksi `Tersimpan` |

---

## Analisa Per Halaman & Masalah UI/Fungsi yang Harus Diperbaiki

### 1. Kerangka Jendela, Custom Window, Drag, & Title Bar
**Screenshot:** `01-initial-empty-workbench.png`, `02-new-tab-params.png`, `15-sidebar-collapsed.png`  
**Lokasi kode:** `app/src/main.rs:19-24`, `app/src/shell/render.rs:42-97`

- **[KRITIS] Custom window & fungsi drag jendela belum ada:**
  - `WindowOptions` di `app/src/main.rs:19-24` menggunakan nilai default (`titlebar: None`, `window_decorations: None`), sehingga Windows menggambar titlebar OS standar di atas, dan di bawahnya aplikasi menggambar bar kedua (`◈ Nyawit API | 2.0.0-alpha.1 | ... | ☰ | ⚙`).
  - Tidak ada area drag jendela (`WindowControlArea::Drag` / handler drag titlebar) pada `title_bar` aplikasi, sehingga titlebar custom tersebut tidak bisa dipakai untuk memindahkan jendela.
  - Tidak ada tombol kontrol jendela custom (Minimize / Maximize / Close) di dalam `title_bar` apabila memakai frameless/custom titlebar.
- **[VISUAL] Ikon jendela Windows kosong:**
  - Di pojok kiri atas bar Windows pada seluruh screenshot, ikon aplikasi tampil sebagai kotak putih generik karena belum ada resource ikon Windows (`.ico` via `winres`/build script) yang di-embed ke binary `nyawit-api.exe`.
- **[FITUR] Command Palette `Ctrl+K` di Titlebar belum ada:**
  - Menurut `docs/DESIGN-V2.md`, titlebar seharusnya memiliki pemicu Command Palette tengah (`430×26`, `Ctrl+K`). Saat ini tidak ada di titlebar; `Ctrl+K` hanya memindahkan fokus ke kotak cari sidebar.

---

### 2. Sidebar (`Koleksi`, `Env`, `Riwayat`)
**Screenshot:** `01-initial-empty-workbench.png`, `09-sidebar-env.png`, `10-sidebar-history.png`, `15-sidebar-collapsed.png`, `17-collection-request-opened.png`  
**Lokasi kode:** `app/src/panels/mod.rs:10-500`, `ui/src/components/tab_tree.rs:155-295`

- **[VISUAL] Chevron ganda pada semua folder:**
  - Terlihat di `01` (`▸  ▸ 01-Auth`) dan `17` (`▾  ▸ 01-Auth`).
  - Penyebab: `folder_rows` di `app/src/panels/mod.rs:255-260` memanggil `.expandable(true)` (yang sudah menggambar chevron `▸`/`▾` di `ui/src/components/tab_tree.rs:234-240`) **sekaligus** mengisi `.glyph("▸")` statis.
- **[VISUAL] Kolom metode HTTP tidak rata / tidak monospace:**
  - Terlihat di `17-collection-request-opened.png`: `POST Register` dan `GET Get Me` tidak sejajar vertikal karena badge metode tidak memakai lebar tetap (`36px` monospace) di `TreeRow`.
- **[VISUAL] Urutan folder mengikuti urutan mentah YAML:**
  - Terlihat di `01-initial-empty-workbench.png`: folder `05-Apps` muncul paling bawah setelah `17-Search`. Perlu pengurutan natural/alfabetis atau mempertahankan posisi logis yang konsisten.
- **[VISUAL] `EmptyState` terbalik argumen (teks raksasa 36px):**
  - Saat daftar koleksi/env/riwayat atau workbench kosong (`01-initial-empty-workbench.png`), `EmptyState::new(id, glyph, title)` dipanggil dengan teks judul sebagai `glyph` (`app/src/workbench/mod.rs:76-80`, `app/src/panels/mod.rs:151-155, 390-394, 475-479`). Akibatnya `"Tidak ada request terbuka"` tampil sebesar `heading * 2.0` (`36px`) di slot ikon glyph dan tanpa deskripsi.
- **[FITUR] Tab `Cookie` dan `Runner` belum ada:**
  - Drawer sidebar baru memiliki 3 tab (`Koleksi`, `Env`, `Riwayat`); `Cookie` dan `Runner` belum tersedia di UI meski sudah ada di `nyawit-core` / `domain`.
- **[FITUR] Panel `Env` hanya read-only (`09-sidebar-env.png`):**
  - Variabel environment (`access_token =`, `base_url = http://localhost:8080`, dst.) hanya ditampilkan sebagai teks statis. Belum ada UI untuk tambah/ubah/hapus variabel, mask nilai sensitif, atau editor `.env`. Nilai kosong seperti `access_token = ` tampak menggantung.
- **[FITUR] Panel `Riwayat` terbatas (`10-sidebar-history.png`):**
  - Klik item riwayat membuka tab `untitled` baru hanya dengan request-nya (tanpa memuat response yang pernah tercatat), tidak bisa disaring, dan seluruhnya berlabel `200` tanpa warna status.
- **[FITUR] Pencarian sidebar (`Ctrl+K`) kurang lengkap (`app/src/panels/mod.rs:159-166`):**
  - Filter `query` hanya mengecek nama koleksi, nama request, dan URL — **tidak mengecek nama folder** dan tidak menyembunyikan folder yang tidak punya kecocokan secara konsisten. Bila hasil pencarian kosong, tidak tampil `EmptyState`.
- **[FITUR] Lebar sidebar terkunci `272px` (`app/src/panels/mod.rs:21`):**
  - Tidak bisa di-resize dengan drag splitter, dan pada ukuran sempit (`16-narrow-880x540.png`) tetap memakan `272px` permanen.

---

### 3. Workbench: Tab Bar, URL Bar, & Sub-tab Editor
**Screenshot:** `02-new-tab-params.png`, `03-editor-headers.png`, `04-editor-body-variables.png`, `05-editor-auth.png`, `06-editor-docs.png`, `17-collection-request-opened.png`  
**Lokasi kode:** `app/src/workbench/mod.rs:15-485`, `app/src/shell/mod.rs:201-229`, `ui/src/components/tab_tree.rs:67-150`, `ui/src/components/text_field.rs:108-229`

- **[KRITIS / VISUAL] Body editor rusak untuk teks multi-baris (`04-editor-body-variables.png`):**
  - Tab `Body` memakai `TextField` satu baris ber-tinggi tetap `h(30px)` dengan `flex_row` dan `overflow_hidden()`.
  - Pada `POST Register` yang memiliki JSON multi-baris, isi body terpotong vertikal di dalam kotak `30px` dan segmen variabel baru (`{{base_url}}`, `{{tidak_ada}}`) berjajar ke kanan di sebelah blok multi-baris.
  - Tombol `Enter` menyisipkan `"\n"` (`app/src/shell/render.rs:823-826`), tetapi komponen editor multi-baris (dengan tinggi fleksibel, nomor baris, wrap/scroll vertikal, syntax highlighting) belum ada.
- **[BUG DATA] `apply_editor_to_document` menimpa tipe body non-JSON (`app/src/shell/mod.rs:216-229`):**
  - Setiap ketikan/simpan saat `body` tidak kosong memaksa `request.body = RequestBody::Json(body_text)` — sehingga tipe body `Xml`, `Raw`, `GraphQl`, `Form`, `Multipart`, `Soap`, `Sparql` dari koleksi yang diimpor akan berubah menjadi `Json` jika disunting.
- **[VISUAL] Celah spasi di sekitar sorotan variabel `{{var}}` (`17-collection-request-opened.png`):**
  - `TextField::text_runs` (`ui/src/components/text_field.rs:138-146`) memberi `.px(px(theme.spacing.xxs))` (`2px`) pada tiap segmen teks biasa maupun variabel, sehingga muncul jarak kosong di antara `{{base_url}}` dan `/api/v1/auth/register`.
- **[VISUAL] Border aktif `Tab` menggambar kotak 4 sisi (`02`, `17`):**
  - `ui/src/components/tab_tree.rs:101-108` memanggil `.border_1().border_color(transparent(c.border)).border_b_2().border_color(c.accent)`. Di GPUI `.border_color(...)` menimpa keempat sisi border sehingga muncul garis cyan di atas, kiri, kanan, dan bawah tab aktif (seharusnya hanya indikator di bawah / atau tepi atas-samping halus tanpa kotak neon penuh).
- **[VISUAL] `Badge` Auth membentang 100% lebar panel (`05-editor-auth.png`):**
  - Di `app/src/workbench/mod.rs:267-278`, `Badge::new("auth-badge", label)` diletakkan langsung di `flex_col()` tanpa `self_start()` atau pembungkus `flex_row`, sehingga pil `"Tanpa auth"` meregang penuh selebar workbench.
- **[VISUAL] Cincin fokus menetap pada `Chip` & `TreeRow` setelah diklik (`03`, `04`, `17`):**
  - `ui/src/components/base.rs:233-237` memberi `.tab_index(...)` dan `.focus(|s| s.border_color(c.accent))` pada semua komponen `interactive`. Saat chip sub-tab atau baris folder diklik, muncul border cyan penuh di atas state `selected`.
- **[FITUR] Editor `TextField` belum bisa Copy/Paste/Cut/Undo, klik kursor, atau scroll teks panjang:**
  - `app/src/shell/render.rs:779-890` hanya menangani `Ctrl+K/B/T/W/S/Enter/A`. **`Ctrl+C`, `Ctrl+V`, `Ctrl+X`, `Ctrl+Z` tidak tersedia**, sehingga tidak bisa paste URL, token, atau JSON.
  - Mengklik bagian tengah teks pada `TextField` hanya mengatur `FocusField` tanpa memindahkan caret; tidak bisa drag-select dengan mouse; dan teks yang lebih panjang dari lebar kotak terpotong tanpa scroll horizontal.
- **[FITUR] Tab `Auth`, `Docs`, `Body`, dan sub-tab lanjutan masih placeholder:**
  - `Auth` (`05`): hanya menampilkan teks *"Auth dari import dipertahankan apa adanya saat kirim. Penyunting auth lengkap masuk ronde berikutnya."*
  - `Docs` (`06`): hanya teks read-only statis tanpa mode edit atau render Markdown.
  - `Body`: belum ada selector tipe body (`None`, `JSON`, `XML`, `Raw`, `Form`, `Multipart`, `GraphQL`, `SOAP`, `SPARQL`, `Binary`) dan tombol Prettify.
  - Sub-tab `Vars`, `Script`, `Tests`, `Settings` (per-request) serta layar protokol **WebSocket**, **SSE**, **gRPC**, dan **GraphQL** belum tersedia di UI v2.
- **[FITUR] Tab bar belum menangani overflow & tutup tab kotor:**
  - Di `app/src/workbench/mod.rs:34-54`, lebar tab tidak dibatasi (`max 230 / min 80`), tidak ada scroll/dropdown tab bila banyak tab dibuka, dan klik `×` langsung menutup tab yang punya perubahan (`dirty` dot amber) tanpa konfirmasi simpan.

---

### 4. Panel Response & Status Bar
**Screenshot:** `07-response-200-ok.png`, `08a-sending-loading.png`, `08-response-error.png`  
**Lokasi kode:** `app/src/workbench/mod.rs:488-562`, `app/src/shell/render.rs:100-125`

- **[FITUR & TATA LETAK] Panel Response terlalu minim & tidak bisa diubah ukurannya:**
  - Tinggi terkunci `h(px(260.0))` (`workbench/mod.rs:531`) tanpa splitter drag untuk memperbesar/memperkecil area response.
  - Hanya menampilkan status badge + metrik singkat + teks body polos (`07-response-200-ok.png`). Belum ada sub-tab **Headers**, **Cookies**, **Tests**, **Timeline**, **Examples**, belum ada format/prettify, nomor baris, tombol Salin/Unduh, dan teks body response tidak bisa diblok/salin dengan mouse.
- **[VISUAL] Tampilan error di panel Response (`08-response-error.png`):**
  - Pesan error panjang hanya dirender di dalam `Badge` 1 baris (`11px`) yang memanjang di header panel response (`Gagal: gagal mengirim request: ...`) sementara seluruh area isi di bawahnya kosong gelap. Sebaiknya error tampil sebagai kartu/detail error di area isi response dengan aksi "Coba lagi".
- **[BUG STATE] Inkonsistensi folder `Storage` antara root data dan workspace aktif (`app/src/shell/mod.rs:137-163`):**
  - `Shell::new` memuat `settings` dan `history` dari `storage` akar (`~/.nyawit-api`), lalu menyimpan `self.storage = ws_storage` (folder workspace aktif). Pada workspace selain default (`workspaces/<slug>/`), `append_history`, `clear_history`, `save_settings` menulis ke folder workspace, berbeda dengan lokasi baca saat startup (`storage` akar).

---

### 5. Overlay, Menu Konteks, Dialog Prompt, & Dialog Pengaturan
**Screenshot:** `11-overlay-workspace-menu.png`, `12-overlay-method-menu.png`, `13-overlay-prompt-dialog.png`, `14-overlay-settings-dialog.png`, `18-overlay-env-menu.png`, `19-overlay-entity-menu.png`  
**Lokasi kode:** `app/src/shell/render.rs:128-775`, `ui/src/components/base.rs:241-249`

- **[KRITIS / VISUAL] Semua menu dropdown/konteks selalu muncul di pojok kiri atas (`11`, `12`, `18`, `19`):**
  - `menu_overlay` (`app/src/shell/render.rs:128-146`) memakai posisi absolut statis `.top(px(title_bar_height + md)).left(px(lg))`.
  - Akibatnya menu Metode HTTP (`12`), menu Environment (`18`, padahal tombol `Local.env` di sebelah kanan!), dan menu Aksi Entitas `⋯` (`19`) semuanya melompat ke pojok kiri atas menutupi pemilih workspace. Menu seharusnya dijangkar (`anchored`) ke koordinat elemen pemicunya atau posisi klik mouse.
- **[VISUAL] Tooltip tertinggal melayang di atas overlay/menu (`11`, `12`, `14`, `18`, `19`):**
  - Tooltip tombol pemicu tetap muncul di atas panel menu atau scrim dialog (contoh: `"Pilih environment"` melayang di kanan atas pada `18`, `"Aksi koleksi"` melayang di samping menu pada `19`, `"Pengaturan"` melayang di pojok kanan atas pada `14`).
- **[KRITIS / VISUAL & FUNGSI] Dialog Pengaturan setengah jadi dan chip melebar penuh (`14-overlay-settings-dialog.png`):**
  - Di `app/src/shell/render.rs:700-775`, chip `"Umum"` dan `"Jaringan"` dimasukkan langsung ke `Dialog` (`flex_col`) sehingga melebar 100% bertumpuk vertikal seperti dua tombol besar, bukan bar tab horizontal.
  - `shell.settings_model.section` diperbarui saat diklik, tetapi **tidak pernah dibaca** saat render — konten `"Umum"` dan `"Jaringan"` identik.
  - Pengaturan masih sangat minim (hanya 2 tombol toggle teks `Alihkan verifikasi TLS` dan `Alihkan ikuti redirect`, tanpa kontrol `Switch`, tanpa edit `timeout_secs`, tanpa Proxy, Sertifikat mTLS/CA, Pintasan Keyboard, Cache, atau Tentang).
- **[UX] Dialog Import hanya input teks path (`app/src/shell/render.rs:593-597`):**
  - `PromptKind::ImportCollection` meminta pengguna mengetik path folder/file secara manual di `TextField` tanpa tombol Browse / file-folder picker OS.

---

### 6. Responsivitas & Ukuran Jendela Minimum (`880×540`)
**Screenshot:** `16-narrow-880x540.png`  
**Lokasi kode:** `app/src/main.rs:22`, `app/src/panels/mod.rs:21`

- Pada lebar `880px`, kontrol utama masih muat tanpa terpotong, tetapi sidebar tetap mengunci `272px` (`~31%` lebar) sehingga area URL dan editor menyempit; belum ada perilaku adaptif (sidebar overlay / auto-collapse di bawah ambang lebar tertentu, atau drag-resize sidebar).

---

## Ringkasan Prioritas Perbaikan (Untuk AI Implementer)

| Prioritas | Masalah | File Utama Terkait |
|---|---|---|
| **P0 — Kritis** | Perbaiki Body editor agar multi-line (tinggi fleksibel, scroll vertikal, jaga varian `RequestBody` lain saat simpan) | `ui/src/components/text_field.rs`, `app/src/workbench/mod.rs`, `app/src/shell/mod.rs` |
| **P0 — Kritis** | Perbaiki penempatan `menu_overlay` agar menempel pada posisi pemicu/klik, bukan pojok kiri atas; sembunyikan tooltip saat overlay aktif | `app/src/shell/render.rs`, `ui/src/components/base.rs` |
| **P0 — Kritis** | Tambahkan dukungan Clipboard (`Ctrl+C/V/X/Z`), klik-posisi kursor, drag-select, dan scroll horizontal di `TextField` | `app/src/shell/render.rs`, `ui/src/components/text_field.rs` |
| **P1 — Tinggi** | Implementasikan custom window (`TitlebarOptions` / `WindowDecorations::Client`), area drag jendela, tombol kontrol jendela, serta embed ikon `.ico` Windows | `app/src/main.rs`, `app/src/shell/render.rs`, `app/build.rs` (baru) |
| **P1 — Tinggi** | Perbaiki cacat visual komponen: `Tab` border bawah saja, `TreeRow` hapus chevron ganda + rapikan kolom method fixed-width, `EmptyState::new` perbaiki urutan argumen, `Badge` Auth & `Chip` Settings tidak full-width stretch, hapus spasi `.px(xxs)` antar segmen teks polos | `ui/src/components/tab_tree.rs`, `ui/src/components/text_field.rs`, `ui/src/components/base.rs`, `app/src/panels/mod.rs`, `app/src/workbench/mod.rs`, `app/src/shell/render.rs` |
| **P1 — Tinggi** | Samakan root `storage` vs `ws_storage` di `Shell` agar `settings`/`history` tidak beda folder pada workspace non-default | `app/src/shell/mod.rs`, `app/src/shell/render.rs` |
| **P2 — Fitur** | Lengkapi dialog `Pengaturan` (bedakan seksi `Umum`/`Jaringan`/lainnya dengan `Switch` & input timeout/proxy/certs), lengkapi panel Response (splitter, sub-tab Headers/Cookies/Timeline, copy/prettify, error card), serta editor `Auth`/`Body` type/`Docs`/Env CRUD | `app/src/shell/render.rs`, `app/src/workbench/mod.rs`, `app/src/panels/mod.rs` |
| **P2 — Fitur** | Tambahkan folder matching & empty-state di pencarian sidebar, urutkan folder secara natural, konfirmasi tutup tab kotor (`dirty`), dan file picker pada Import | `app/src/panels/mod.rs`, `app/src/workbench/mod.rs`, `app/src/shell/actions.rs` |
