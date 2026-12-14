# Review & Verifikasi Tampilan — Nyawit API (`2.0.0-alpha.2`)

Tanggal verifikasi: 2026-12-14  
Binary yang diuji: `C:/Users/ringga/AppData/Local/nyawit-dev/target/debug/nyawit-api.exe` (Windows, DPI 125% / `1718×1084` fisik, serta uji jendela sempit `880×540`).  
Hasil test otomatis: `cargo test -p app -p ui` lulus (**37 passed** di `app`, **32 passed** di `ui`, 0 failed); `cargo build -p app` sukses.

---

## Ringkasan Status

Sebagian besar isu pada `alpha.1` sudah diperbaiki di `alpha.2` dan terverifikasi langsung di Windows (custom titlebar + drag jendela, command palette `Ctrl+K`, body multi-baris, overlay terjangkar, clipboard `Ctrl+C/V`, splitter sidebar & response, sidebar 5 tab, dan error card).  
Masih tersisa beberapa bug nyata dan celah fitur yang perlu diperbaiki pada putaran berikutnya (lihat daftar masalah di bawah).

---

## Daftar Screenshot Baru (`docs/screenshots/`)

| File | Halaman / State yang Diuji |
|---|---|
| `docs/screenshots/01-initial.png` | Tampilan awal, titlebar custom, urutan folder natural, single chevron, `EmptyState` |
| `docs/screenshots/02-command-palette.png` | Command Palette `Ctrl+K` dengan pencarian fuzzy (`register`) |
| `docs/screenshots/03-request-opened-params.png` | Tab request terbuka (`POST Register`), indikator tab bawah, tab `Params`, URL bar `{{base_url}}` |
| `docs/screenshots/04-editor-headers.png` | Editor sub-tab `Headers` |
| `docs/screenshots/05-editor-body-multiline.png` | Editor sub-tab `Body` multi-baris + nomor baris + 10 tipe body + `Prettify JSON` |
| `docs/screenshots/06-editor-auth.png` | Editor sub-tab `Auth` (5 tipe dasar + `Badge` tidak lagi melebar 100%) |
| `docs/screenshots/07-editor-docs.png` | Editor sub-tab `Docs` (`Sunting` / `Pratinjau` Markdown) |
| `docs/screenshots/08-editor-script.png` | Editor sub-tab `Script` (pre-request & post-response `bru.*`) |
| `docs/screenshots/09-editor-tests.png` | Editor sub-tab `Tests` (script test + ringkasan assertion) |
| `docs/screenshots/10-response-200-ok.png` | Response `200 OK` (JSON multi-baris, nomor baris, 6 sub-tab response, metrik) |
| `docs/screenshots/11-splitter-resized.png` | Uji drag `sidebar_splitter` & `response_splitter` (lebar sidebar & tinggi response berubah) |
| `docs/screenshots/12-bug-stale-response-on-error.png` | **[BUG]** Request baru gagal (`http://127.0.0.1:1/fail`), tetapi response `200 OK` lama tetap tampil |
| `docs/screenshots/13-response-error-card.png` | Tampilan `error_card` pada tab baru tanpa response sebelumnya (`Coba lagi`, `Salin error`) |
| `docs/screenshots/14-sidebar-env.png` | Sidebar tab `Env` (daftar variabel, mask, edit, hapus, `+ Tambah variabel`) |
| `docs/screenshots/15-sidebar-history.png` | Sidebar tab `Riwayat` (filter, status badge, durasi) |
| `docs/screenshots/16-sidebar-cookie.png` | Sidebar tab `Cookie` (empty state + form tambah cookie) |
| `docs/screenshots/17-sidebar-runner.png` | Sidebar tab `Runner` (pilih koleksi, folder, tag, delay, data file, `Switch` bail/tests-only) |
| `docs/screenshots/18-overlay-method-menu.png` | Menu dropdown `POST ▾` terjangkar di bawah tombol pemicu tanpa tooltip melayang |
| `docs/screenshots/19-overlay-env-menu.png` | Menu dropdown `Local.env` terjangkar di kanan bawah pemicu |
| `docs/screenshots/20-settings-umum.png` | Dialog `Pengaturan` (`Umum`, `Jaringan`, `Script & Keybindings`, `Cache`, `Tentang`) |
| `docs/screenshots/21-narrow-880x540.png` | Jendela minimum `880×540`: sidebar otomatis ciut (`< 1024px`) & tombol `☰` muncul di tab bar |

---

## Yang Sudah OK (Terbukti di Uji Langsung)

- **Custom Window, Drag, & Kontrol Jendela (`01`, `21`):** Titlebar OS standar sudah hilang (`appears_transparent` + `WindowDecorations::Client`), drag titlebar memindahkan posisi jendela (`before=(101,59) -> after=(201,109)`), tombol Maximize (`win-max`) dan Close (`ExitCode=0`) berfungsi, ikon `.ico` sudah terpasang.
- **Command Palette `Ctrl+K` (`02`):** Mencari fuzzy dan membuka request langsung lewat `Enter`.
- **Sidebar & Komponen (`01`, `03`, `14`–`17`):** `EmptyState` rapi, chevron folder tunggal, urutan folder natural (`05-Apps` di posisi benar), 5 tab drawer (`Koleksi | Env | Riwayat | Cookie | Runner`) berfungsi, `Tab` aktif hanya bergaris bawah, spasi artifak di sekitar `{{variabel}}` hilang, `Badge` dan `Chip` tidak full-width stretch.
- **Overlay & Tooltip (`18`, `19`):** Menu dropdown menempel tepat di pemicu dan tooltip disembunyikan saat overlay terbuka.
- **Clipboard, Splitter, & Response (`10`, `11`, `13`):** `Ctrl+A` + `Ctrl+V` menempel URL dari clipboard, request HTTP ke server lokal sukses `200 OK`, drag `sidebar_splitter` & `response_splitter` mengubah ukuran panel secara live.

---

## Masalah yang Belum OK & Harus Diperbaiki

### 1. [BUG KRITIS — `12-bug-stale-response-on-error.png`] Response sukses lama menutupi error request baru
- **Gejala:** Pada tab yang sebelumnya punya response `200 OK`, ketika pengguna mengirim request baru yang gagal (mis. `http://127.0.0.1:1/fail`), status bar di kiri bawah menampilkan `Gagal: gagal mengirim request...`, tetapi **panel Response tetap menampilkan badge `200` dan JSON body lama** — `error_card` tidak muncul.
- **Lokasi kode:**
  - `app/src/shell/mod.rs:860-919` (`Shell::send`): tidak mengosongkan `self.response = None` saat pengiriman dimulai maupun pada cabang `(None, Some(error))` / `(None, None)`.
  - `app/src/workbench/mod.rs:1193` & `1265-1270` (`response_panel`): hanya menggambar `error_card` jika `shell.response.is_none()`, sehingga `shell.response` lama menutupi `shell.response_error`.
- **Perbaikan yang diharapkan:** Kosongkan `response` saat kirim baru/gagal (atau prioritaskan `response_error` di `header` dan `content` `response_panel`), sehingga `error_card` selalu tampil saat pengiriman terakhir gagal.

### 2. [BUG VISUAL — `05-editor-body-multiline.png`] Baris bawah editor `Body` terpotong saat panel response tinggi
- **Gejala:** Ketika `response_height` besar (mis. `536` di `settings.yaml`), baris ke-5 JSON pada `Body` (`"confirm_password": "SecurePass123!"`) terpotong setengah di tepi bawah area editor tanpa area scroll yang nyaman.
- **Lokasi kode:** `app/src/workbench/mod.rs` (area `editor-scroll` + komponen multi-baris `multiline_field`).
- **Perbaikan yang diharapkan:** Pastikan container editor `Body` / `Script` / `Tests` / `Docs` menggulir penuh di dalam `editor-scroll` (atau punya scrollbar internal + padding bawah) agar baris terbawah tidak pernah terpotong setengah.

### 3. [UX / VISUAL — `06`, `08`, `09`, `11-splitter-resized.png`] Focus ring pada `Chip` setelah klik & placeholder sidebar terpotong
- **Gejala:**
  - Setelah mengklik `Chip` sub-tab (`Body`, `Docs`, `Tests`, `Sunting`), cincin fokus (`border_color(c.accent)`) tetap tertinggal di `Chip` terakhir meski pengguna sudah berinteraksi ke area lain.
  - Saat sidebar dipersempit lewat splitter (`~245px` di `11-splitter-resized.png`), teks placeholder kotak pencarian `"Cari koleksi, folder, request…  Ctrl+F"` terpotong di sebelah kanan menjadi `"… Ctrl"`.
- **Lokasi kode:** `ui/src/components/base.rs` (style `:focus` pada `Chip`/kontrol non-teks) dan `app/src/panels/mod.rs:92`.

### 4. [FITUR BELUM LENGKAP — `20-settings-umum.png`, `06-editor-auth.png`, `15-sidebar-history.png`]
- **Live Zoom & Font Size (`20-settings-umum.png`):** `font_size` dan `zoom_percent` sudah tersimpan di `settings.yaml`, tetapi belum menskala `Theme` secara live saat nilai diubah (masih tertulis *"skala tema live menyusul di ronde poles"*).
- **Editor `Auth` lanjutan (`06-editor-auth.png`):** Baru tersedia 5 tipe (`Tanpa auth`, `Inherit`, `Bearer`, `Basic`, `API Key`). Tipe lanjutan yang sudah ada di `nyawit-core` (`Digest`, `NTLM`, `OAuth1`, `OAuth2`, `AWS SigV4`, `EdgeGrid`, `WSSE`) belum memiliki form penyunting di UI.
- **Detail `Riwayat` & `Timeline`:** Klik item `Riwayat` (`15-sidebar-history.png`) baru memuat request tanpa snapshot response lama; tab `Response > Timeline` belum merinci waktu DNS/TLS/TTFB.
- **Editor `.env`:** Tab `Env` (`14-sidebar-env.png`) sudah mendukung CRUD variabel environment YAML, namun editor file `.env` mentah belum tersedia di UI.
