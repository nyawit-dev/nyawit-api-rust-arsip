# UI Standards — publish gate

Standar tampilan Nyawit API, diukur dari Bruno (referensi yang
dipakai Tuan) dan diaudit per permukaan. Dokumen ini adalah
**publish gate**: aplikasi hanya boleh diklaim layak publish
bila semua baris checklist PASS atau tercatat sebagai batas
platform. Baris yang belum terbukti ditandai **FAIL**, bukan
dianggap lulus.

- Terakhir diaudit: Ronde 7 (perbaikan FAIL Ronde 6), v1.4.0,
  working tree Ronde 5/6/7 (belum commit saat audit).
- Metode: audit kode + grep bukti (`file:line`), token
  terukur dari sumber Bruno, kontras dihitung dari nilai hex.
- **Visual belum terverifikasi**: VM headless, tidak ada
  tangkapan layar. Semua PASS di bawah adalah PASS kode;
  rasa visual akhir menunggu tes Tuan di mesin sendiri.

## Vonis gate

**BELUM layak publish** menurut gate ini: masih ada baris
FAIL (lihat hitungan di bawah) — scrollbar belum bisa
distyling di GPUI, tema terang belum satu bahasa komponen
dengan default, spacing/motion token belum menyeluruh,
aktivasi keyboard baris kustom belum umum, dan visual belum
terverifikasi. Ronde 7 menutup URL bar, crate mati mock/git,
form env/cookie, cap scroll, Docs bertumpuk, dan aktivasi
Enter/Space komponen baku.

| Kelompok checklist | PASS | FAIL |
|---|---|---|
| Token (Bruno vs sekarang) | 31 | 5 |
| State komponen | 8 | 2 |
| Permukaan | 22 | 2 |
| **Total** | **61** | **9** |

## Tabel token (Bruno vs sekarang)

Default style `Material3` / palet `neutral_gray`
(`pkg/ui/src/theme.rs`), densitas `Density::DESKTOP`
(`pkg/ui/src/style.rs:197-248`, satu geometri untuk keenam
style). Satuan px.

| Token | Bruno | Sekarang | Vonis |
|---|---|---|---|
| Font UI / mono | Inter / Fira Code | Inter / JetBrains Mono | PASS |
| Skala font xs/sm/base/md/lg/xl | 11/12/13/14/16/18 | 11/12/13/14/16/18 (`typography`, tes `theme.rs:586-591`) | PASS |
| Bobot body/label/emphasis | 400/500/600 | 400/500/600; tab/nav/menu 400 di style label-medium | PASS |
| Line-height kontrol/body | 1 / ~1,45 | token berpasangan `text()`+`line()`; body 18/13≈1,38 | PASS |
| Skala spacing | empiris 2/3/4/6/8/10/12/16 | token `space::` dipakai 42x di pkg/ui (`components.rs`+`style.rs`, nilai identik grid 4px); feature/app masih utility gap_*/px_* dengan nilai sama, langkah 2/3/6/10 belum dipakai | FAIL |
| Radius sm/base/md/lg/xl | 4/6/8/10/12 | button/card/field 6, chip/nav 4 (`style.rs:799-803`); modul `radius` 4/6/8/10/12 | PASS |
| Border width | 1; fokus tetap 1 | 1; fokus ring 1px di atas border transparan cadangan, tidak menggeser layout | PASS |
| Ramp border gelap | #2a2a2a/#333/#444/#555 | divider #2a2a2a, outline_variant #333, border #444, outline #555 | PASS |
| Ramp latar gelap | bg #1a1a1a, mantle #222224, surface0 #26292b | sama persis (`neutral_gray`) | PASS |
| Teks gelap + kontras di bg | #ccc/#bbb/#aaa/#999 | sama; kontras terhitung 10,8 / 9,1 / 7,5 / 6,1 : 1 | PASS |
| Primary | amber #e2a93d | cyan #35b6c9 (identitas Nyawit, disengaja), kontras 7,2:1 di bg | PASS |
| Selected/hover | flat, satu langkah lebih terang | `row_hover_bg` #222224, `row_selected_bg` #26292b, tanpa pill bertint | PASS |
| Placeholder | subtext @ 60% | `placeholder` = #aaa @ 0,6 | PASS |
| Warna method | pastel; PUT=PATCH oranye, POST indigo | pastel; GET #73e89a, POST #79c8f6, PUT=PATCH #f6ab79, DELETE #e26c5a (tes `theme.rs:598-604`); label teks polos lebar 52, 11/600, tanpa chip | PASS |
| Shadow dropdown | none + border 1px | panel menu flat + border; dialog shadow level 2 | PASS |
| Titlebar | h36 kustom | token `title_bar_h: 36` ada, komponen tidak ada; chrome native OS | FAIL |
| Status bar | h24, font 12 | h24, font 12, env tidak ikut terpotong (`shell/widgets.rs:20-60`) | PASS |
| Tab request | folder-tab menyatu, min 80 max 180, font 13/400, close 22 | h32 folder-tab menyatu, min 80 max 200, method dot+label 9px, slot close 22 selalu dipesan | PASS |
| Sub-tab (Params/Headers/…) | chip terisi abu, font 12, tanpa underline | chip terisi `row_selected_bg`, font 12/400, tanpa underline/cyan, h28, badge count/dot | PASS |
| URL bar | h33,6 satu grup, radius 6 | h34 satu grup radius 6, latar `theme.bg` (bg halaman), ikon globe dihapus (Ronde 7) | PASS |
| Button xs/sm/base | ~19/24/28 | 20/24/28 (`button_xs/sm_h`, `button_h`) | PASS |
| Icon-button | 20/22/24/28/32 | 20/22/24 (xs/sm/md), ikon 12-14, tooltip wajib di pola baku | PASS |
| Chip/segmented | ~18-24 | 20/24 | PASS |
| Input/select | ~19/30, radius 6, border #444 | field 30, compact 24, radius 6, border #444, fokus 1px | PASS |
| Baris tree | h25,6, tanpa gap, method teks | token `tree_row_h` 26; baris collections h28, method teks polos, tanpa chevron/send di request | PASS |
| Tabel KV | grid, baris 35, border sel #2a | grid dua kolom inline-edit, `table_row_h` 35, header sejajar | PASS |
| Menu item | ~27, font 12 | `menu_item_h` 28, font 12, panel pad 4 | PASS |
| Checkbox / switch | 14 r2 / 32x16-36x20 thumb 12 | 14 / 36x20 thumb 12, radius penuh | PASS |
| Count badge | 16, font 11 | `badge_h` 16, badge netral (bukan selalu merah) | PASS |
| Tooltip | font 11, pad 4/8, bg mantle + border | font 11, pad 4/8, mantle + border #333, max-w 320 | PASS |
| Scrollbar | lebar 5, thumb #343331, hover | tidak ada styling; scrollbar overlay bawaan GPUI | FAIL |
| Splitter | garis 1px, area tangkap lebar | garis 1px di area 8px, hover #444 (`components.rs:921`) | PASS |
| Tema terang | palet terang satu bahasa komponen | palet `MinimalLight` sudah Bruno (#fff/#f8f8f8/#f1f1f1, teks #343434, border #efefef/#e5e5e5/#ccc/#b3b3b3) tapi bahasa komponen beda (tab/field underline) dan primary biru; default tidak punya varian terang | FAIL |
| Motion | transisi 0,1-0,2 dtk | token `motion` dipakai di loading/enter; hover instan (GPUI) | FAIL |
| Varian ukuran per komponen | button 5, icon 5, input 2, checkbox 4, toggle 3 | button/icon/chip 3, field 2; checkbox/switch 1 | PASS |
| Bypass token teks | — | `text_sm/xs/lg` = 0 di kode hidup (hanya komentar); crate mock/git keluar workspace (Ronde 7) | PASS |


## Matriks state komponen

Kontrak bersama di `pkg/ui`: `focusable()` (tab_index 0 +
focus-visible ring primary 1px + tint) dan `apply_disabled()`
(opacity 0,45 + tab_index -1 + kursor panah) di
`style.rs:474-512`; renderer melewatkan hover/active saat
disabled. Handler klik pemanggil tetap wajib memeriksa
kondisi disabled yang sama (GPUI tidak memblokir klik) —
pola ini diikuti, mis. mode tab response.

| State | Status | Bukti / catatan |
|---|---|---|
| Default | PASS | semua renderer style |
| Hover | PASS | state-layer di renderer + helper lokal (tree, method gRPC, mode tab, baris runner) |
| Pressed/active | PASS | `.active(` di renderer dan helper lokal |
| Focus-visible (keyboard) | PASS | `focusable()` tab_index 0 + ring 1px; tab request/close/toggle/url segment/sub-tab/KV ikut |
| Disabled | PASS | parameter disabled di facade (`button_disabled`, `icon_button_disabled`, chip/menu/tab/switch/checkbox); dipakai nyata mis. response tanpa data, GraphQL |
| Selected | PASS | flat satu langkah lebih terang, bukan pill bertint |
| Kursor pointer + tooltip ikon | PASS | `icon_button_tooltip` pola baku; tidak ada icon-button tanpa tooltip di permukaan hidup |
| Aktivasi keyboard Enter/Space | PASS | kontrak `on_click` (GPUI memetakan Enter/Space elemen terfokus ke `ClickEvent::Keyboard`): 116 situs button/chip/icon-button/menu/switch/checkbox/select/tab dimigrasi dari `on_mouse_down`, helper `components::on_activate` + `ActivatableComponent::render_activate` untuk struct wrapper, stepper ikut; `on_click` 124 di kode hidup |
| Hit target | FAIL | close tab 22 dan checkbox 14 di bawah 24; disengaja demi densitas Bruno tapi tetap risiko misclick |
| Satu sistem komponen | FAIL | menu/tab/field sudah satu sistem; helper lokal masih ada (tree_item, method_row, mode_tab, log_row) walau sekarang mengikuti kontrak state yang sama |

## Checklist per permukaan

| Permukaan | Vonis | Bukti / sisa |
|---|---|---|
| Shell + status bar | PASS | kosong tanpa tab ada empty-state; banner melayang tidak mencuri tinggi; status bar h24 |
| Drawer (Koleksi/Env/Cookie/Riwayat/Runner) | PASS | tab dari `MODE_TABLE` satu sumber, `go()` menyinkronkan tab; workspace satu baris dropdown; terakhir dibuka bisa diklik; Runner tab hidup |
| Tab bar request | PASS | folder-tab, method berwarna, slot close tetap, env selector tooltip |
| Overlay (env/palette/notifikasi/changelog/overflow) | PASS | `dialog_panel` tanpa clamp 360; anchor ke trigger; palette scroll-to-selected + footer hint; changelog heading; notifikasi severity+waktu |
| Settings | PASS | header+footer Simpan sticky, ikon per seksi, stepper ringkas, seksi AI/Beta mati dihapus |
| Navigasi / UI mati | PASS | halaman mati sudah dihapus; crate `feature-mock`/`feature-git` dikeluarkan dari workspace members + `exclude` (direktori tetap, tidak ter-compile; `cargo metadata` bersih) Ronde 7 |
| Editor: URL bar | PASS | grup h34 bg halaman tanpa ikon globe + caret-follow scroll (tes `caret_scroll_offset`) |
| Editor: sub-tab + KV | PASS | urutan Bruno, GraphQL Docs hanya untuk GraphQL, KV grid inline-edit, secret preview dimask (`masked_preview` + tes) |
| Editor: Body/Auth/Script/Docs | PASS | editor mengisi panel, Auth field per jenis, kontrol Body kontekstual; Docs toggle Edit/Pratinjau satu pane penuh (Ronde 7); clutter Body masuk baris visual |
| Response | PASS | tab Body/Headers/Tests/Visualize/Examples/Timeline, toolbar wrap (tidak memotong aksi), panel scroll sendiri, stream dibatasi+scroll, aksi disabled tanpa response |
| Collections | PASS | baris h28 method teks, menu konteks klik-kanan + tombol menu per baris, rename inline, empty-state pencarian "Tidak ada hasil", badge hitungan kanan |
| Environments | PASS | editor terstruktur nama+scope+baris KV kunci/nilai/secret (sudah ada, audit Ronde 6 keliru menyebut blob); validasi murni `build_environment` + 2 tes invalid/valid Ronde 7, event Save sama |
| Cookies | PASS | tambah cookie field terpisah Domain/Nama/Nilai/Path + tombol Tambah/Enter, validasi `build_cookie` + 2 tes, galat tampil, event Changed sama (Ronde 7) |
| History | PASS | waktu+durasi+status, catatan "15 terakhir", empty-state ringkas, Enter memuat |
| WebSocket | PASS | log `scroll_fill` mengisi pane (cap 320 dihapus), root h_full/min_h_0 |
| gRPC | PASS | daftar method `scroll_fill` (cap 240 dihapus), panel hasil flex_1/h_full (cap 360 dihapus) |
| Runner | PASS | tinggi natural di scroll drawer, cap 640 + scroll bersarang dihapus |
| Menu/dialog | PASS | satu sistem menu pkg/ui, item h28, dialog selebar permintaan |
| Empty state | PASS | satu komponen + varian ringkas drawer; pencarian tanpa hasil ikut |
| Bahasa UI | PASS | Indonesia satu bahasa, istilah teknis Bruno dipertahankan (Params/Headers/Body/Auth/Vars/Tests); judul panel lama berbahasa Inggris sudah hilang |
| Tipografi/zoom | PASS | teks token di semua permukaan hidup; zoom/font-size menskalakan seluruh UI hidup |
| Aksesibilitas kontras | PASS | teks utama 10,8:1, muted 7,5:1, faint 6,1:1 di bg gelap; placeholder 60% |
| Keyboard menyeluruh | FAIL | komponen baku Enter/Space lulus (matriks state); baris kustom (tree/env/cookie/method/mode-tab/segmen URL) masih mouse-only di luar sub-tab/menu/KV/riwayat/palette |
| Visual terverifikasi | FAIL | headless; belum ada tangkapan layar Ronde 5/6 yang dinilai |


## Kegagalan tersisa & batas platform

1. **Aktivasi keyboard baris kustom** — komponen baku
   (button/chip/icon-button/menu/switch/checkbox/select/tab/
   stepper) sudah Enter/Space lewat kontrak `on_click`
   (Ronde 7; renderer tidak bisa memasang `on_key_down`
   sendiri karena aksi milik pemanggil, GPUI memetakan
   Enter/Space terfokus ke `ClickEvent::Keyboard`). Sisa
   mouse-only: baris kustom tree/env/cookie/method/mode-tab
   dan segmen URL bar.
2. **Scrollbar tidak bisa distyling** — GPUI 0.3 tidak
   menyediakan styling scrollbar (lebar/thumb/hover ala Bruno
   5px #343331). Batas platform saat ini; scrollbar overlay
   bawaan dipakai apa adanya.
3. **Titlebar native** — tidak ada chrome kustom h36 ala
   Bruno; jendela memakai titlebar OS. Token `title_bar_h`
   disiapkan bila nanti diputuskan kustom. Keputusan produk,
   bukan bug.
4. **Visual belum terverifikasi headless** — densitas/warna/
   state terbukti di kode dan tes token, rasa visual (jarak,
   kesejajaran, animasi) belum. Yang perlu dilihat Tuan:
   drawer+tree, tab request, URL bar, sub-tab, tabel KV,
   response, settings, menu, dialog, tema terang, zoom,
   form cookie baru, toggle Docs, log WebSocket/gRPC penuh.
5. **Tema terang beda bahasa komponen** — `MinimalLight`
   paletnya sudah Bruno tapi tab/field underline dan primary
   biru; style default tidak punya varian terang satu bahasa.
   Kontras muted terang #838383 di putih 3,8:1 (di bawah
   4,5:1) — sama seperti Bruno, tapi tetap dicatat.
6. **Spacing/motion token belum menyeluruh** — token
   `space::` kini dipakai di pkg/ui (42x, nilai sama dengan
   utility lama), feature/app masih gap_*/px_*; hover instan
   tanpa transisi.
7. **Hit target kecil** — close tab 22, checkbox 14.
8. **Satu sistem komponen belum tuntas** — helper lokal
   (tree_item, method_row, mode_tab, log_row) mengikuti
   kontrak state yang sama tapi belum jadi komponen pkg/ui.

Ditutup Ronde 7: URL bar bg halaman tanpa globe, crate
mock/git keluar workspace, editor env terstruktur terverifikasi
tes, form cookie terpisah, cap scroll WebSocket/gRPC/Runner,
Docs toggle Edit/Pratinjau, aktivasi Enter/Space komponen baku.

## Cara memperbarui gate ini

Setiap ronde: audit ulang baris FAIL, ubah vonis hanya
dengan bukti `file:line`/tes/tangkapan layar, perbarui
hitungan, dan jangan klaim publishable selama FAIL > 0 di
luar batas platform yang tercatat (butir 2-3 di atas).
