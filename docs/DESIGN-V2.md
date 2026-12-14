# Design v2 — Nyawit API (reset UI, satu tema Hutan Malam)

Status: **kontrak desain untuk rebuild v2** · Target pertama:
`2.0.0-alpha.1` · Pasangan dokumen: `docs/ARCHITECTURE-V2.md`
(arsitektur), `docs/UI-STANDARDS.md` (publish gate), `docs/PARITY.md`
(paritas fungsi). Sumber visual: `docs/design-options/option-a-hutan-malam.html`
(Opsi A, dipilih). Bila dokumen ini dan mockup Opsi A berbeda, dokumen
ini yang menang; perbedaan yang disengaja dicatat eksplisit (§3.1).

Dokumen ini adalah spesifikasi yang bisa diaudit: setiap klaim berupa
angka token, baris matriks, atau butir checklist. Tidak ada permukaan
yang boleh diklaim selesai hanya karena "sudah mirip mockup".

## 1. Keputusan desain inti

1. **Satu tema: Hutan Malam.** Tidak ada style lain, tidak ada varian
   terang, tidak ada pemilih tema di v2 alpha. Kontrak `ThemeStyle`
   (ARCHITECTURE-V2 §6) tetap ada sebagai batas komponen, tetapi hanya
   satu implementasi yang terdaftar; `match` registry tetap exhaustive
   sehingga style kedua kelak tidak bisa masuk setengah jadi. Ini
   menggantikan rekomendasi D3 di ARCHITECTURE-V2 (Material3 gelap +
   terang) untuk alpha: identitas visual tunggal dulu, paritas fungsi
   tidak dikorbankan untuk varian tema.
2. **Bahasa komponen, bukan sekadar palet.** Ciri Hutan Malam yang wajib
   hadir persis di tiga permukaan tanda tangan (§2.3) dan tidak menyebar
   jadi dekorasi di mana-mana. Di luar tiga itu, komponen adalah
   komponen desktop rapat biasa: flat, border 1px, tanpa glow, tanpa
   foto, tanpa gradasi dekoratif.
3. **Densitas desktop, diukur.** Baris/toolbar 24–36px, font dasar 13,
   langkah spacing kecil (2/3/4/6/8/10/12/16). Ukuran sentuh ala mobile
   Material adalah cacat, bukan pilihan gaya.
4. **Token saja.** Komponen membaca token dari Global `Theme`; tidak ada
   hex mentah, px ajaib, atau utility teks berukuran tetap yang
   mengabaikan zoom di kode screen/panel. Pelanggaran dicari dengan grep
   guard di publish gate.
5. **Tidak ada UI mati.** Setiap tombol, menu, shortcut, dan label yang
   tampil harus bekerja. Permukaan AI/Git/Mock sudah dihapus
   (ARCHITECTURE-V2 D2) dan tidak boleh muncul lagi sebagai menu,
   tab, atau setting nonaktif.
6. **Satu bahasa UI: Bahasa Indonesia.** Istilah teknis yang sudah baku
   di Bruno dipertahankan apa adanya (Params, Headers, Body, Auth,
   Vars, Script, Tests, Docs, Cookies, Timeline). Pesan memakai
   sentence case; frasa empty-state konsisten (§6.4).

## 2. Token Hutan Malam (tabel terukur)

Nilai diambil persis dari token Opsi A. Kontras dihitung dari nilai hex
(WCAG relative luminance) terhadap latar pemakaian sebenarnya; vonis
memakai ambang skill UI/UX: teks utama ≥ 7:1, teks redup ≥ 4,5:1,
placeholder jelas lebih ringan dari teks asli.

### 2.1 Warna

| Token | Nilai | Dipakai untuk | Kontras terukur | Vonis |
|---|---|---|---|---|
| `canvas` | `#0C1410` | latar shell, strip tab workbench | — | PASS |
| `sidebar` | `#090F0C` | sidebar/drawer, titlebar, status bar | — | PASS |
| `editor` | `#0F1914` | pane editor, tab aktif (menyatu) | — | PASS |
| `response` | `#0A120E` | pane response | — | PASS |
| `surface` | `#14201A` | field, kartu env, palette trigger | — | PASS |
| `raised` | `#1A2A21` | grup URL, badge | — | PASS |
| `hover` | `#1E3026` | latar hover baris/kontrol | — | PASS |
| `selected` | `#264234` | latar baris terpilih (flat) | teks utama di atasnya 8,2:1 | PASS |
| `border` | `#22362B` | hairline: divider, border panel/menu | — | PASS |
| `border-strong` | `#2E4A3A` | border kontrol saat hover/fokus pendamping | — | PASS |
| `text` | `#D3E2D8` | teks utama | 13,4:1 di `editor` | PASS |
| `text-2` | `#A9BDB2` | teks sekunder/label | 9,1:1 di `editor` | PASS |
| `text-3` | `#7E9487` | teks redup/meta | 5,5:1 di `editor` | PASS |
| `placeholder` | `#5F7669` | placeholder saja, bukan teks isi | 3,7:1 di `editor` | PASS (placeholder) |
| `accent` | `#2FD6A3` | aksi utama (Kirim), fokus, indikator aktif | 10,0:1 di `canvas` | PASS |
| `accent-hover` | `#4FE3B4` | hover aksi utama | — | PASS |
| `accent-pressed` | `#22B98A` | pressed aksi utama | — | PASS |
| `accent-ink` | `#06231A` | teks/ikon di atas `accent` | 8,9:1 di `accent` | PASS |
| `accent-tint` | `rgba(47,214,163,.12)` | latar lembut aksen (mark, baris kode aktif 0,055) | — | PASS |
| `sap` | `#E5B85C` | variabel `{{ }}`, dot dirty, env aktif | 9,7:1 di `editor` | PASS |
| `sap-tint` | `rgba(229,184,92,.13)` | latar chip variabel | — | PASS |
| `method-get` | `#5EC8E6` | label GET (teks polos) | 10,0:1 di `sidebar` | PASS |
| `method-post` | `#7EE08A` | label POST | 11,9:1 di `sidebar` | PASS |
| `method-put` | `#E5B85C` | label PUT | 9,7:1 di `sidebar` | PASS |
| `method-patch` | `#C9A7EB` | label PATCH | 9,4:1 di `sidebar` | PASS |
| `method-delete` | `#F1917F` | label DELETE/DEL | 8,4:1 di `sidebar` | PASS |
| `method-head` | `#9DB4A7` | label HEAD/OPTIONS | — | PASS |
| `status-2xx` | `#3ECF9B` | chip status sukses | 9,6:1 di `response` | PASS |
| `status-3xx` | `#5EC8E6` | chip status redirect | — | PASS |
| `status-4xx` | `#E5B85C` | chip status klien | — | PASS |
| `status-5xx` | `#F1917F` | chip status server/error | — | PASS |
| `syntax-key` | `#9FD8C0` | kunci JSON/kode | — | PASS |
| `syntax-string` | `#E4D29A` | string kode | — | PASS |
| `syntax-number` | `#7ED0E8` | angka kode | — | PASS |
| `syntax-bool` | `#C9A7EB` | boolean/null kode | — | PASS |
| `syntax-punct` | `#6E8578` | tanda baca kode | — | PASS |
| `syntax-comment` | `#5F7669` italic | komentar kode | 3,7:1 di `editor` | PASS (komentar) |
| `line-number` | `#46594D` | nomor baris tidak aktif | 2,4:1 di `editor` | PASS (dekoratif; baris aktif naik ke `text-3`) |
| `danger-hover-bg` | `#5A2B26` / teks `#F5C6BE` | hover tombol tutup jendela, aksi destruktif terkonfirmasi | — | PASS |

Aturan warna yang mengikat:

- Selected = flat satu langkah lebih terang (`selected`) + spine aksen
  (§2.3); hover = `hover`. Dilarang pill bertint terangkat.
- Method/status adalah **teks berwarna polos**, bukan chip terisi,
  kecuali chip status response (satu-satunya chip status terisi).
- Variabel `{{nama}}` selalu `sap` di atas `sap-tint` dengan underline
  dotted `sap`, di URL, body, script, dan response — tidak ada
  permukaan yang menampilkan variabel tanpa highlight (bug Ronde 4 v1
  tidak boleh terulang). Variabel tak terdefinisi: `status-5xx` +
  tooltip "Variabel tidak ditemukan di lingkungan aktif".
- Secret selalu dimask di pratinjau/saran; tidak pernah tampil polos
  di daftar, palette, atau notifikasi.

### 2.2 Tipografi, spacing, geometri, gerak

| Token | Nilai | Catatan |
|---|---|---|
| Font UI | Inter (fallback Noto Sans, DejaVu Sans, system-ui) | chrome, label, isi |
| Font mono | JetBrains Mono (fallback DejaVu Sans Mono, ui-monospace) | URL, kode, method, metrik, kbd |
| Skala font | 11 / 12 / 13 / 14 / 16 / 18 | dasar 13; baris tree 12,5; kode/URL 12,5; micro-label 11 |
| Bobot | 400 isi · 500 label · 600 penekanan | tab aktif 500, folder 500, judul 600 |
| Line-height | kontrol 1 · isi ~1,4 · kode 1,62 | token berpasangan ukuran+line-height |
| Micro-label | 11 / 600 / letter-spacing 0,09em / uppercase | judul seksi sidebar & pane |
| Spacing | 2 / 3 / 4 / 6 / 8 / 10 / 12 / 16 | langkah kecil wajib dipakai; gap menyusut sebelum kontrol membesar |
| Radius kontrol | `6px 6px 6px 3px` | satu sudut "leaf-base" 3px (kiri bawah) |
| Radius menu/panel/kartu | `8px 8px 8px 3px` | sudut leaf-base yang sama |
| Radius dialog | 12 (sudut leaf-base 3) | dialog mendapat lebar yang diminta, tanpa clamp diam-diam |
| Border | 1px; fokus tidak menebalkan border | ring fokus 1px + halo aksen 3px `rgba(47,214,163,.14)` di grup URL/field fokus |
| Ikon | glyph 15 (kecil 11–13), stroke 1,6, round cap/join | ikon vektor satu set; tombol ikon-saja wajib tooltip |
| Kbd | mono 10,5, border `border`, border-bawah 2, radius 4, line-height 16 | hanya untuk shortcut yang benar-benar bekerja |
| Shadow | menu/dropdown flat + border 1px; dialog shadow level 2 | tidak ada glow |
| Scrollbar | tipis, muncul saat hover (target lebar 5) | bila GPUI tidak bisa styling: batas platform tercatat, bukan diakali |
| Motion | 0,1–0,2 dtk ease untuk overlay/panel; hover instan | tidak ada animasi dekoratif; hormati reduced-motion bila platform memberi sinyal |
| Zoom | skala font global menskalakan **semua** teks token | tidak ada teks berukuran tetap yang lolos dari zoom |

### 2.3 Tiga permukaan tanda tangan (maksimum, tidak lebih)

1. **Frond spine** pada baris tree terpilih: rib aksen 3px di kiri,
   inset atas/bawah 3px, takik leaflet 45° di ujung atas
   (`clip-path: polygon(0 6px, 100% 0, 100% 100%, 0 100%)`).
2. **Leaf-tip chamfer** pada tombol Kirim: sudut kanan atas terpotong
   11px, sudut kiri bawah 3px
   (`polygon(0 0, calc(100%-11px) 0, 100% 11px, 100% 100%, 3px 100%, 0 calc(100%-3px))`).
3. **Tapered underline** pada sub-tab aktif dan tab dokumen aktif:
   garis aksen 2px yang menirus di ujung kanan (potongan 6–7px).

Watermark frond di sidebar (opacity 0,055, tidak menerima pointer,
tidak menggeser layout) adalah satu-satunya ornamen latar yang
diizinkan. Mark brand memakai frond yang sama dalam kotak
`accent-tint` berborder aksen 35%.


## 3. Pembagian layar & spesifikasi layout

### 3.1 Kerangka akar

```
┌────────────────────────────────────────────────────────────────┐
│ Titlebar 36                                                    │
├──────────────┬─────────────────────────────────────────────────┤
│ Sidebar 272  │ Workbench                                       │
│ (drawer)     │  Tab dokumen 34                                 │
│              │  Baris URL: grup 36                             │
│              │  Sub-tab editor 30                              │
│              │  ┌ Editor ───────┬ Response ────────────────┐   │
│              │  │               │                          │   │
│              │  └───────────────┴──────────────────────────┘   │
├──────────────┴─────────────────────────────────────────────────┤
│ Status bar 28                                                  │
└────────────────────────────────────────────────────────────────┘
```

| Daerah | Ukuran | Aturan |
|---|---|---|
| Titlebar | tinggi **36** | §3.2 |
| Sidebar/drawer | lebar **272** default, bisa diciutkan | §3.3 |
| Tab dokumen workbench | tinggi **34** | §3.5 |
| Grup URL | tinggi **36** (baris URL total 56 termasuk padding 11 atas / 9 bawah, padding sisi 14) | §3.6 |
| Sub-tab editor & response | tinggi **30** | §3.7 |
| Split editor/response | editor 54% / response 46% default (kanan); 55/45 bila di bawah | §3.8 |
| Status bar | tinggi **28** | §3.9 — **delta dari mockup Opsi A (26)**: 28 adalah nilai yang mengikat |

Grid akar: baris `36 / 1fr / 28`, kolom `272 / 1fr`. Daerah tengah
tidak pernah punya tinggi tetap; editor dan response berbagi seluruh
tinggi jendela yang tersisa (tidak ada ruang kosong raksasa di tengah,
tidak ada editor kotak tetap dengan scroll bersarang). Satu kontainer
scroll per daerah.

Responsif (jendela sempit, bukan mobile):

- Lebar < 1100: split response pindah ke bawah editor secara otomatis
  (pilihan kanan/bawah pengguna tetap dihormati bila pernah diubah
  manual); tab dokumen tetap satu baris dengan overflow (§3.5).
- Lebar < 760: sidebar mulai dalam keadaan ciut; membuka sidebar
  menampilkannya sebagai overlay di atas workbench (Esc menutup,
  fokus kembali ke pemicu).
- Tidak ada breakpoint yang menyembunyikan aksi wajib: aksi yang tidak
  muat masuk menu overflow `…`, bukan hilang.

### 3.2 Titlebar (36)

Isi kiri→kanan: mark frond 24 + "Nyawit API" 13/600 + crumb workspace/
collection aktif 12 `text-3` (nama aktif `text-2`/500, terpotong
ellipsis, tidak mendorong palette) · pemicu command palette di tengah
(lebar 430, tinggi 26, `surface`, placeholder "Cari request atau
perintah…" + kbd `Ctrl K`) · tombol ikon Pengaturan · kontrol jendela
(min/max/tutup, lebar 34, hover tutup `danger-hover-bg`).

- Seluruh titlebar adalah area drag jendela kecuali kontrol interaktif.
- Bila platform tidak mengizinkan chrome kustom, titlebar native OS
  dipakai dan baris ini dicatat sebagai batas platform di gate —
  palette/crumb/pengaturan pindah ke baris toolbar 36 di bawahnya,
  bukan hilang.
- Palette membuka overlay command palette (§6.2); crumb workspace
  membuka pemilih workspace (§5.1).

### 3.3 Sidebar / drawer (272, collapsible)

- Lebar default 272; bisa ditarik 220–380 (splitter garis 1px, area
  tangkap 8px, hover `border-strong`); lebar tersimpan per sesi.
- Ciut total ke 0 lewat tombol ciut di kepala sidebar, `Ctrl+B`, atau
  menu overflow. Saat ciut, workbench mengambil seluruh lebar; status
  bar tetap menampilkan lingkungan aktif sehingga konteks tidak hilang.
  Membuka kembali mengembalikan lebar dan tab drawer terakhir.
- Susunan vertikal sidebar:
  1. **Baris workspace** (36): nama workspace aktif + chevron (pemilih
     workspace, §5.1), tombol ikon ciut sidebar di kanan.
  2. **Tab drawer** (30): Koleksi · Env · Cookie · Riwayat · Runner
     (§3.4).
  3. **Isi panel aktif** (flex, satu scroll): panel sesuai tab drawer,
     masing-masing screen dengan kontrak Screen (ARCHITECTURE-V2 §5).
  4. **Kaki lingkungan** (hanya di tab Koleksi): micro-label
     "Lingkungan" + kartu env aktif (dot `sap`, nama 12,5/600, host
     mono 10,5 `text-3`, chevron atas/bawah); klik membuka pemilih
     lingkungan (§5.5). Di tab lain kaki ini tidak tampil agar tidak
     ada dua sumber kebenaran visual untuk env.
- Latar `sidebar`, border kanan 1px `border`. Watermark frond §2.3.

Panel Koleksi (isi tab Koleksi):

- Kepala panel: micro-label "Koleksi" + tombol ikon Request baru,
  Impor, Overflow `…` (26×26, tooltip wajib).
- Filter: field 28, `surface`, ikon cari 13, placeholder "Saring
  koleksi…", kbd `Ctrl P`; menyaring tree secara langsung; hasil
  kosong menampilkan empty-state pencarian (§6.4), bukan tree kosong
  diam.
- Tree: baris 27, radius kontrol, indent anak 15 + garis panduan
  `border` 1px + padding 5. Folder: chevron 12 (berputar -90° saat
  tertutup), nama 12,5/500 `text`, hitungan mono 10,5 `text-3` di
  kanan. Request: method mono 10/600 lebar tetap 36 berwarna token
  method, nama 12,5 `text-2` ellipsis, **tanpa chevron** (daun tidak
  punya chevron), aksi baris (menu `…`) hanya muncul saat hover/
  terpilih/fokus. Terpilih: `selected` + frond spine + nama 500.
- Tree bisa di-scroll penuh sampai baris terakhir; tidak ada teks/
  footer yang menutupi baris bawah (bug menu tak bisa scroll Ronde 4
  v1 adalah regresi terlarang; diuji di gate).
- Klik request membuka/mengaktifkan tab dokumen (idempoten per origin:
  klik yang sama tidak menduplikasi tab). Klik folder memilih +
  buka/tutup. Klik kanan membuka menu konteks entitas (§5).

Panel drawer lain (satu pola kepala: micro-label + aksi ikon + filter
bila daftarnya panjang):

- **Env**: daftar lingkungan (dot aktif, nama, scope Global/Workspace),
  editor terstruktur nama + scope + tabel KV kunci/nilai/secret,
  editor `.env`. Aksi §5.5.
- **Cookie**: daftar per domain, form tambah Domain/Nama/Nilai/Path
  terpisah, validasi tampil di tempat.
- **Riwayat**: waktu + method + URL + status + durasi; Enter/klik
  memuat ke tab baru; keterangan retensi ("15 terakhir" atau nilai
  settings sebenarnya) selalu tampil.
- **Runner**: pemilih collection/folder, urutan, delay, filter tag,
  data file, Jalankan/Stop, hasil live per request + ringkasan;
  membaca store yang sama dengan panel Koleksi (tanpa salinan data).

### 3.4 Tab drawer

- Satu strip, tinggi 30, lima tab teks 12,5: Koleksi, Env, Cookie,
  Riwayat, Runner. Aktif: teks `text`/500 + tapered underline aksen;
  tidak aktif `text-3`, hover `text`. Badge hitungan hanya bila ada
  yang perlu perhatian (mis. hasil runner gagal), bukan dekorasi.
- Tab terakhir dibuka tersimpan dan dipulihkan saat aplikasi dibuka.
- Keyboard: `Ctrl+Shift+1..5` memilih tab drawer; panah kiri/kanan
  berpindah saat strip terfokus; Enter/Space mengaktifkan.
- Mengganti tab drawer tidak mengubah tab dokumen, seleksi tree, atau
  draft apa pun.

### 3.5 Workbench & tab dokumen (34)

- Strip tab: tinggi 34, latar `canvas`, border bawah `border`,
  padding kiri 4 kanan 8, gap 2. Tab: padding 0 8 0 12, lebar maks
  230, font 12,5, radius atas 7, method mono 10/600 berwarna + nama
  ellipsis. Tidak aktif `text-3` (hover `text-2` di atas `surface`);
  aktif latar `editor` menyatu dengan pane di bawah, teks `text`/500,
  tapered underline aksen di atas (inset 10).
- Slot tutup 18×18 selalu dipesan (layout tidak bergeser saat hover);
  tab dirty menampilkan dot `sap` 7 di slot yang sama menggantikan
  ikon tutup sampai hover, saat hover ikon tutup muncul. Tooltip tab:
  method + nama penuh + path collection/folder.
- Tombol `+` tab baru (tooltip "Tab baru (Ctrl T)") setelah tab
  terakhir; di kanan strip: tombol ikon posisi response (kanan/bawah)
  dan overflow tab bila tab meluber (daftar semua tab, bisa dicari).
  Tab yang meluber tidak mengecil di bawah 80 dan tidak membungkus ke
  baris kedua.
- Klik tengah menutup tab; klik kanan tab membuka menu tab (Tutup,
  Tutup lainnya, Tutup di kanan, Duplikat tab, Simpan, Buka di
  Koleksi). Menutup tab dirty meminta konfirmasi (Simpan / Buang /
  Batal), tidak pernah membuang diam-diam.
- Tanpa tab terbuka: workbench menampilkan empty-state (§6.4) dengan
  aksi Request baru, Impor, dan daftar request terakhir — bukan layar
  kosong.

### 3.6 Baris URL (grup 36)

Satu grup menyatu, tinggi 36, latar `raised`, radius panel leaf,
border `border-strong`; saat fokus border `accent` + halo 3px.
Isi grup kiri→kanan:

1. **Pemilih method**: mono 12/700 berwarna token method, padding sisi
   12, chevron 12 `text-3`, pemisah border kanan; klik membuka menu
   method (GET/POST/PUT/PATCH/DELETE/HEAD/OPTIONS + jenis
   GraphQL/WebSocket/gRPC bila request jenis itu). Tidak ada pemilih
   jenis terpisah di luar grup ini.
2. **Field URL**: mono 12,5, padding sisi 12, highlight `{{variabel}}`
   `sap`, query string `text-3`, placeholder "Masukkan URL atau
   tempel cURL…". Tempel cURL terdeteksi dan diubah jadi request.
   Teks panjang scroll mengikuti caret; tidak membungkus.
3. Di luar grup, kanan: **chip lingkungan** 36 (dot env + nama 12,5/500
   + chevron; klik = pemilih lingkungan §5.5) dan **tombol Kirim** 36
   (leaf-tip chamfer, `accent`, teks `accent-ink` 13/600, ikon panah,
   kbd `Ctrl ↵`). Saat request berjalan Kirim berubah jadi **Stop**
   (teks + ikon stop, latar `danger-hover-bg` saat hover) dan
   menekan `Ctrl+Enter` lagi membatalkan. Kirim nonaktif hanya bila
   URL kosong, dengan tooltip alasan.

### 3.7 Sub-tab editor & response (30)

- Editor, urutan tetap ala Bruno: **Params · Headers · Body · Auth ·
  Vars · Script · Tests · Docs**, lalu **Settings** (per-request) di
  ujung kanan sebelum Simpan. GraphQL menampilkan sub-tab GraphQL
  (query/variables) menggantikan Body mentah; WebSocket/gRPC memakai
  sub-screen dokumennya sendiri (§6.1) dengan strip yang sama
  polanya. Sub-tab 30, padding sisi 10, font 12,5; aktif `text`/500 +
  tapered underline; badge hitungan mono 10 (min lebar 16, `raised`,
  border `border`) untuk Params/Headers/Vars/Tests; dot aksen 6 untuk
  Auth/Script yang terisi tanpa hitungan bermakna. Di kanan strip:
  tombol Simpan (ikon + "Simpan" + kbd `Ctrl S`), nonaktif saat tidak
  dirty dengan tooltip "Tidak ada perubahan".
- Response: **Body · Headers · Cookies · Tests · Timeline · Examples**
  (font 12, padding sisi 9), badge hitungan yang sama; sub-tab tanpa
  data nonaktif dengan tooltip alasan, bukan hilang (strip tidak
  bergeser antar-response).
- Panah kiri/kanan berpindah sub-tab saat strip terfokus; badge/dot
  tidak pernah menjadi satu-satunya penanda (teks tab tetap terbaca).

### 3.8 Split editor/response

- Default kanan: editor 54% / response 46%. Mode bawah: editor 55% /
  response 45%. Rasio bisa ditarik (splitter garis 1px `border`, area
  tangkap 8px, hover `border-strong`, kursor resize), minimum pane
  320 (kanan) / 180 tinggi (bawah), rasio + mode tersimpan per sesi.
- Kepala pane editor 36: micro-label nama sub-tab aktif (mis. "Body")
  + kontrol kontekstual sub-tab itu (mis. pemilih format JSON) di
  kiri; aksi ikon (Format `Shift+Alt+F`, Salin) di kanan. Kepala pane
  response 36: chip status (24, radius `12px 12px 12px 4px`, latar
  status 12%, border status 40%, mono 12/700) + metrik mono 11,5
  (`text-3`, nilai `text-2`/500: durasi, ukuran) di kiri; aksi ikon
  Cari `Ctrl F`, Salin, Unduh di kanan. Toolbar response satu baris;
  aksi yang tidak muat masuk overflow, tidak membungkus dan tidak
  memotong aksi.
- Isi pane mengisi sisa tinggi (flex), satu scroll per pane. Kode:
  mono 12,5, line-height 1,62, nomor baris lebar 44 rata kanan
  padding kanan 14, baris aktif latar aksen 0,055, padding vertikal
  12. Tabel KV adalah grid: header sejajar sel, baris 32, border sel
  `border`, edit inline, kolom aktif/nonaktif (checkbox), secret
  dimask dengan tombol intip per baris.
- Response kosong (belum kirim): empty-state ringkas di pane response
  ("Belum ada response — tekan Ctrl+Enter untuk mengirim"), kepala
  pane tetap tampil dengan aksi nonaktif bertooltip. Loading tidak
  menggeser layout: chip status diganti indikator berjalan di tempat
  yang sama. Timeline (bila ada) menempel di bawah pane response:
  bar 5px segmen DNS/TCP/TLS/Server berwarna token + legenda mono
  10,5; tidak mengambil tinggi pane kode lebih dari kebutuhan
  legendanya.

### 3.9 Status bar (28)

Tinggi 28, latar `sidebar`, border atas `border`, font 11,5 `text-3`,
segmen padding sisi 10 dipisah border kiri `border`, nilai penting
`text-2`/500. Kiri→kanan: lingkungan aktif (dot + nama; klik =
pemilih lingkungan) · workspace aktif · keadaan simpan ("Tersimpan
lokal" + ikon centang `status-2xx`, atau "Menyimpan…", atau galat
simpan `status-5xx` yang bisa diklik untuk detail — galat persistensi
tidak pernah ditelan) · spacer · posisi response (kanan/bawah, klik
mengalihkan) · zoom % (klik = reset 100%) · petunjuk `Ctrl K`
Perintah. Segmen yang tidak relevan pada konteks saat ini
disembunyikan, bukan ditampilkan nonaktif; nama lingkungan tidak
pernah terpotong oleh segmen lain (segmen lain yang menyusut dulu).


## 4. Aturan aksi (berlaku untuk semua entitas)

Matriks §5 adalah **wajib**: aksi yang terdaftar harus ada di permukaan
yang ditandai, bekerja, dan teruji. Aksi yang sama di menu konteks,
toolbar, palette, dan shortcut adalah **satu `AppAction`** dari registry
yang sama (ARCHITECTURE-V2 §5/§7.2) — label, ikon, dan shortcut tidak
boleh desync antarpermukaan.

- **Menu konteks**: klik kanan pada entitas, dan tombol `…` yang muncul
  saat hover/fokus/terpilih pada baris yang sama, membuka menu yang
  sama persis. Menu item tinggi 28, font 12, panel padding 4, radius
  panel leaf, flat + border 1px, ikon 14 + label + shortcut rata kanan
  `text-3`. Grup dipisah divider `border`; aksi destruktif di grup
  terakhir, teks `status-5xx`. Menu menempel ke pemicu dan dijepit ke
  viewport; Esc menutup dan mengembalikan fokus ke baris asal.
- **Toolbar**: tombol ikon 26×26 di kepala panel/strip terkait, tooltip
  wajib (label + shortcut). Toolbar hanya memuat aksi buat/impor/
  overflow dan aksi atas seleksi saat ini; sisanya di menu konteks
  agar toolbar tidak penuh.
- **Shortcut**: `Ctrl` berarti `Cmd` di macOS. Shortcut entitas hanya
  aktif saat fokus di tree/panel entitas itu (bukan saat mengetik di
  field teks, kecuali shortcut global bertanda †). Semua shortcut bisa
  dikustomisasi di Settings dan tersimpan; label di menu/tooltip
  mengikuti kustomisasi.
- **Konfirmasi**: hapus entitas yang berisi data (collection, folder
  berisi, workspace, lingkungan) selalu konfirmasi dialog yang menyebut
  nama + jumlah isi + akibatnya. Hapus folder memindahkan request ke
  induk (tidak menghapus data) dan dialog menyatakan itu. Hapus
  request tunggal: konfirmasi, atau undo lewat notifikasi (salah satu,
  konsisten). Tidak ada penghapusan diam-diam.
- **Rename inline** di tempat (bukan dialog): Enter menyimpan, Esc
  batal, nama kosong/duplikat ditolak dengan pesan di tempat dan
  editor tetap terbuka.
- **Duplikat/kloning** memberi nama "… (salinan)" dan langsung memilih
  hasil salinan. **Salin/Tempel** bekerja antar-folder dan
  antar-collection dalam workspace yang sama.
- **Pindah**: geser naik/turun + menu "Pindah ke…" (pemilih folder/
  collection tujuan). Drag-drop tree hanya bila GPUI mendukungnya
  matang; ketiadaannya dicatat sebagai batas platform dengan pengganti
  geser+menu+panah yang berfungsi setara (paritas v1).
- Aksi yang tidak berlaku pada keadaan saat ini tampil **nonaktif
  dengan tooltip alasan** di menu (bukan hilang), kecuali aksi yang
  secara struktural tidak ada untuk entitas itu.

## 5. Matriks aksi wajib per entitas

Legenda: ● wajib ada · ○ tidak berlaku. "Toolbar" = kepala panel/strip
entitas itu; "Shortcut" berlaku saat entitas terpilih/terfokus.

### 5.1 Workspace

Permukaan utama: pemilih workspace (baris workspace di sidebar +
crumb titlebar), menu konteks pada baris workspace di pemilih.

| Aksi | Menu konteks | Toolbar | Shortcut |
|---|---|---|---|
| Beralih ke workspace ini | ● | ● (klik baris) | `Ctrl+Shift+W` buka pemilih † |
| Workspace baru | ● | ● (di pemilih) | — |
| Ganti nama (inline) | ● | ○ | `F2` |
| Overview & variabel workspace (buka dokumen) | ● | ○ | — |
| Docs workspace (Markdown) | ● | ○ | — |
| Pindah collection ke workspace lain… | ● | ○ | — |
| Buka folder data di file manager | ● | ○ | — |
| Hapus workspace (konfirmasi; workspace bawaan tidak bisa dihapus, nonaktif + tooltip) | ● | ○ | `Del` |

Beralih workspace memulihkan tab drawer, tab dokumen, dan lingkungan
aktif workspace itu; draft dirty di workspace asal ditanya dulu
(Simpan/Buang/Batal), tidak hilang diam-diam.

### 5.2 Collection

Permukaan utama: baris collection di tree tab Koleksi, kepala panel
Koleksi.

| Aksi | Menu konteks | Toolbar | Shortcut |
|---|---|---|---|
| Request baru di collection ini | ● | ● (`+` kepala panel) | `Ctrl+N` † (di collection terpilih/terakhir) |
| Folder baru | ● | ● (overflow kepala panel) | `Ctrl+Shift+N` |
| Collection baru | ● (di area kosong tree) | ● (overflow kepala panel) | — |
| Impor… (file/folder, auto-detect format) | ● (area kosong) | ● (ikon impor) | `Ctrl+Shift+I` † |
| Buka/tutup (expand/collapse) | ● | ○ | `Enter`/`Space`, panah kanan/kiri |
| Buka/tutup semua folder | ● | ● (overflow) | — |
| Jalankan collection (Runner) | ● | ○ | `Ctrl+Shift+R` |
| Pengaturan collection (auth/headers/vars/script/tests/docs/preset/proxy/certs/OpenAPI) | ● | ○ | — |
| Docs collection | ● | ○ | — |
| Ganti nama (inline) | ● | ○ | `F2` |
| Duplikat collection | ● | ○ | `Ctrl+D` |
| Salin / Tempel | ● | ○ | `Ctrl+C` / `Ctrl+V` |
| Geser naik / turun | ● | ○ | `Alt+↑` / `Alt+↓` |
| Pindah ke workspace lain… | ● | ○ | — |
| Ekspor… (YAML/Postman/OpenCollection/OpenAPI/ZIP/HTML docs) | ● | ○ | — |
| Sinkron OpenAPI (bila sumber tersimpan; selain itu nonaktif + tooltip) | ● | ○ | — |
| Buka folder collection di file manager | ● | ○ | — |
| Hapus collection (konfirmasi + jumlah request) | ● | ○ | `Del` |

### 5.3 Folder

Permukaan utama: baris folder di tree (bersarang berapa pun dalamnya).

| Aksi | Menu konteks | Toolbar | Shortcut |
|---|---|---|---|
| Request baru di folder ini | ● | ○ | `Ctrl+N` saat folder terpilih |
| Subfolder baru | ● | ○ | `Ctrl+Shift+N` saat folder terpilih |
| Buka/tutup | ● | ○ | `Enter`/`Space`, panah kanan/kiri |
| Jalankan folder (Runner) | ● | ○ | `Ctrl+Shift+R` saat folder terpilih |
| Pengaturan folder (auth/headers/docs warisan) | ● | ○ | — |
| Docs folder | ● | ○ | — |
| Ganti nama (inline) | ● | ○ | `F2` |
| Duplikat folder (beserta isi) | ● | ○ | `Ctrl+D` |
| Salin / Tempel (beserta isi) | ● | ○ | `Ctrl+C` / `Ctrl+V` |
| Geser naik / turun | ● | ○ | `Alt+↑` / `Alt+↓` |
| Pindah ke folder/collection lain… | ● | ○ | — |
| Ekspor folder… | ● | ○ | — |
| Hapus folder (request pindah ke induk; dialog menyatakan itu) | ● | ○ | `Del` |

### 5.4 Request

Permukaan utama: baris request di tree, tab dokumen, strip sub-tab
editor.

| Aksi | Menu konteks | Toolbar | Shortcut |
|---|---|---|---|
| Buka (tab dokumen; idempoten per origin) | ● | ○ | `Enter` |
| Kirim / Stop | ● | ● (tombol Kirim) | `Ctrl+Enter` † |
| Simpan | ● (menu tab) | ● (strip sub-tab) | `Ctrl+S` † |
| Simpan sebagai… (nama + tujuan) | ● | ○ | `Ctrl+Shift+S` † |
| Simpan semua tab dirty | ● (menu tab) | ● (overflow strip tab) | `Ctrl+Alt+S` † |
| Ganti nama (inline di tree; dari tab membuka rename yang sama) | ● | ○ | `F2` |
| Duplikat request | ● | ○ | `Ctrl+D` |
| Salin / Tempel | ● | ○ | `Ctrl+C` / `Ctrl+V` |
| Salin sebagai cURL / kode (curl, HTTPie, fetch, Python, Go, Rust) | ● | ○ | — |
| Geser naik / turun | ● | ○ | `Alt+↑` / `Alt+↓` |
| Pindah ke folder/collection lain… | ● | ○ | — |
| Beri/ubah tag | ● | ○ | — |
| Simpan response sebagai example | ● (pane response) | ● (overflow response) | — |
| Ekspor request… | ● | ○ | — |
| Tutup tab / tutup lainnya / tutup di kanan | ● (menu tab) | ● (× tab) | `Ctrl+W` † |
| Tab baru / buka kembali tab tertutup | ● (menu tab) | ● (`+` strip tab) | `Ctrl+T` † / `Ctrl+Shift+T` † |
| Tab berikut / sebelumnya | ○ | ○ | `Ctrl+Tab` / `Ctrl+Shift+Tab` † |
| Hapus request (konfirmasi atau undo) | ● | ○ | `Del` |

### 5.5 Environment (lingkungan)

Permukaan utama: tab drawer Env, kartu env kaki sidebar, chip env di
baris URL, segmen env status bar — keempatnya membuka pemilih/editor
yang sama.

| Aksi | Menu konteks | Toolbar | Shortcut |
|---|---|---|---|
| Aktifkan lingkungan ini | ● | ● (klik baris/chip) | `Ctrl+E` buka pemilih † |
| Lingkungan baru | ● | ● (`+` kepala panel Env) | — |
| Edit (nama, scope Global/Workspace, tabel KV, secret) | ● | ● (klik baris terpilih) | `Enter` |
| Ganti nama (inline) | ● | ○ | `F2` |
| Duplikat lingkungan | ● | ○ | `Ctrl+D` |
| Tampilkan/sembunyikan nilai secret (per baris, default tersembunyi) | ● | ● (ikon intip per baris) | — |
| Impor lingkungan… | ● | ● (overflow panel Env) | — |
| Ekspor lingkungan… (YAML/Postman; secret ditanya ikut/tidak) | ● | ○ | — |
| Nonaktifkan (tanpa lingkungan aktif) | ● (di pemilih) | ● (baris "Tanpa lingkungan" di pemilih) | — |
| Hapus lingkungan (konfirmasi; bila aktif, aktivasi dilepas dan status bar menyatakan itu) | ● | ○ | `Del` |

### 5.6 Shortcut global & navigasi (di luar entitas)

| Aksi | Shortcut |
|---|---|
| Command palette | `Ctrl+K` † |
| Saring koleksi / buka cepat request | `Ctrl+P` † |
| Ciutkan/buka sidebar | `Ctrl+B` † |
| Tab drawer Koleksi/Env/Cookie/Riwayat/Runner | `Ctrl+Shift+1..5` † |
| Pengaturan | `Ctrl+,` † |
| Cari di response / editor aktif | `Ctrl+F` † |
| Format body/script | `Shift+Alt+F` |
| Zoom masuk / keluar / reset | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` † |
| Tutup overlay teratas / batal | `Esc` (selalu overlay teratas dulu) |
| Keluar aplikasi (tanya simpan bila dirty) | `Ctrl+Q` † |

Semua shortcut di §5 muncul di command palette dengan label yang sama
dan bisa dicari; palette mencari aksi, request, collection, folder,
lingkungan, dan seksi Settings.


## 6. Permukaan lain

### 6.1 Screen & sub-screen

- **Settings**: screen dengan nested navigator sendiri (Umum, Tampilan
  & zoom, Pintasan, Proxy, Sertifikat, Cache, Tentang). Kepala +
  kaki Simpan sticky; draft per field; Simpan = Effect persistensi,
  galat simpan tampil, tidak ditelan. Tidak ada seksi AI/Beta/tema.
  Pintasan bisa dikustomisasi di sini (§4).
- **WebSocket / SSE / gRPC**: sub-screen dokumen di workbench yang
  sama (tab, baris URL/koneksi, strip sub-tab, pane log/hasil flex
  penuh tanpa cap tinggi). Connect/Stop jelas; menutup tab membatalkan
  sesi; log scroll mengikuti ekor dengan tombol "ke bawah" saat
  pengguna scroll ke atas.
- **Runner**: panel drawer (§3.3) + hasil live; Stop selalu terlihat
  selama berjalan; hasil per request bisa diklik membuka request-nya.
- **Tentang/Changelog**: overlay dialog, bukan screen terpisah.

### 6.2 Overlay (satu host, urutan stack = urutan z = urutan Esc)

Command palette, pemilih workspace, pemilih lingkungan, menu konteks,
menu method, menu overflow, dialog konfirmasi/form, notifikasi,
Tentang. Aturan: menempel ke pemicu (popover) atau terpusat (dialog/
palette); dijepit ke viewport; popover non-modal tidak memblokir
aplikasi; dialog mendapat lebar yang diminta; membuka menyimpan fokus
sebelumnya, menutup mengembalikannya; Esc menutup yang teratas saja.
Palette: input cari + daftar hasil scroll-ke-terpilih + kaki petunjuk
shortcut; panah + Enter; hasil dikelompokkan (Aksi/Request/Collection/
Lingkungan/Settings). Notifikasi: severity + waktu, tidak mencuri
tinggi layout (melayang), aksi undo bila relevan.

### 6.3 Menu & dialog

Satu sistem menu untuk semua menu (§4). Dialog: radius dialog leaf,
kepala judul 14/600, isi 13, kaki aksi kanan (Batal ghost + aksi utama
aksen; destruktif memakai `status-5xx`). Form dalam dialog memakai
komponen field yang sama dengan editor; validasi tampil di bawah field
yang salah, bukan hanya notifikasi.

### 6.4 Keadaan kosong, loading, galat

Satu komponen empty-state (varian ringkas untuk sidebar/pane sempit):
ikon 20 `text-3`, judul 13/500, satu kalimat penjelasan 12,5 `text-3`,
satu aksi utama bila ada. Wajib ada untuk: tanpa workspace/collection,
tree hasil saring kosong ("Tidak ada hasil untuk "…"" + aksi bersihkan
saringan), tanpa tab dokumen, response belum dikirim, riwayat kosong,
cookie kosong, lingkungan kosong, hasil palette kosong, runner belum
dijalankan. Loading dan galat tidak menggeser layout; galat jaringan/
simpan/import tampil dengan penyebab + aksi coba lagi, dan import satu
file rusak tidak menggagalkan seluruh import (peringatan per file).

## 7. Matriks state komponen

Setiap komponen interaktif mengimplementasikan state ini **di komponen
bersama** (`ui/`), bukan di titik panggil (ARCHITECTURE-V2 §6).
Komponen stateless = struct props + `impl Component`; stateful
(`TextField`, `CodeField`, `KvTable`, `TreeView`, `Select`, `Tabs`)
= Entity class dengan Model/Intent sendiri. Varian ukuran adalah prop
(button xs/sm/base 20/24/28; icon-button 20/22/24/26; field 28/30/36;
chip 20/24), bukan komponen terpisah. Helper lokal yang melewati
komponen bersama adalah cacat: promosikan atau hapus.

| State | Spesifikasi visual & perilaku |
|---|---|
| Default | token §2; label/ikon terbaca tanpa hover |
| Hover | latar `hover` (atau `accent-hover` untuk aksi utama), teks naik satu tingkat; kursor pointer |
| Pressed/active | latar satu langkah lebih gelap dari hover / `accent-pressed`; tidak ada pergeseran layout |
| Focus-visible | ring aksen 1px (+ halo 3px pada field/grup URL), `tab_index` 0, urutan tab logis mengikuti urutan visual; fokus terlihat tanpa mouse |
| Disabled | opacity 0,45, `tab_index` -1, kursor panah, tanpa hover/pressed; handler memeriksa kondisi yang sama (GPUI tidak memblokir klik); tooltip alasan bila tidak jelas |
| Selected | flat `selected` (+ frond spine di tree, tapered underline di tab); tidak pernah hanya dibedakan warna — posisi/bobot teks ikut berubah |
| Loading | indikator di tempat kontrol yang sama, label tetap, kontrol tidak bisa diaktivasi ganda, layout tidak bergeser |
| Error/invalid | border `status-5xx` + pesan 12 di bawah field; tidak hanya warna (ikon/teks ikut) |
| Dirty | dot `sap` (tab, sub-tab) / penanda di tombol Simpan; hilang setelah simpan berhasil |

Per komponen (● = state wajib, ○ = tidak berlaku):

| Komponen | Default | Hover | Pressed | Focus-visible | Disabled | Selected | Keyboard |
|---|---|---|---|---|---|---|---|
| Button (utama/ghost/destruktif) | ● | ● | ● | ● | ● | ○ | Enter/Space |
| Icon-button (+ tooltip wajib) | ● | ● | ● | ● | ● | ● bila toggle | Enter/Space |
| Chip lingkungan / segmented | ● | ● | ● | ● | ● | ● | Enter/Space, panah |
| Tab dokumen / sub-tab / tab drawer | ● | ● | ● | ● | ● (sub-tab response) | ● | Enter/Space, panah, `Ctrl+Tab` (dokumen) |
| Baris tree (folder/request/collection) | ● | ● | ● | ● | ○ | ● | panah, Enter, `F2`, `Del`, menu konteks via tombol Menu/`Shift+F10` |
| Baris daftar (env/cookie/riwayat/runner) | ● | ● | ● | ● | ○ | ● | panah, Enter, `F2`/`Del` bila entitas §5 |
| Menu item | ● | ● | ● | ● | ● | ● bila pilihan aktif (centang) | panah, Enter, Esc, ketik-untuk-cari |
| TextField / CodeField / field URL | ● | ● (border) | ○ | ● | ● | ○ (seleksi teks internal) | edit penuh, clipboard, Home/End, panah |
| Select / pemilih method / pemilih env | ● | ● | ● | ● | ● | ● (nilai aktif) | Enter/Space buka, panah, Esc |
| Checkbox / switch | ● | ● | ● | ● | ● | ● (checked) | Space |
| Sel tabel KV | ● | ● | ○ | ● | ● (baris nonaktif) | ● (sel aktif) | Tab antar sel, Enter edit/simpan, Esc batal |
| Splitter sidebar/split pane | ● | ● | ● (saat tarik) | ● | ○ | ○ | panah mengubah ukuran saat terfokus |
| Segmen status bar yang bisa diklik | ● | ● | ● | ● | ○ | ○ | Enter/Space |

Hit target minimum 24×24 untuk kontrol mandiri; pengecualian densitas
yang disengaja dan tercatat: × tab 18 (slot 18 dalam tab 34) dan
checkbox 14 di dalam baris KV 32 (seluruh sel adalah target klik).
Baris kustom (tree/env/cookie/method/tab) wajib bisa diaktivasi
keyboard — mouse-only adalah FAIL gate, bukan batas platform.

Aksesibilitas: kontras §2.1; fokus terlihat di semua elemen
interaktif; Esc menutup overlay teratas; shortcut terdokumentasi di
Settings + palette dan benar-benar bekerja; secret dimask; zoom
menskalakan semua teks; warna tidak pernah satu-satunya penanda
(method/status selalu teks, selected selalu bentuk/bobot, error selalu
pesan).

## 8. Checklist publish gate

Gate lengkap dan status per baris hidup di `docs/UI-STANDARDS.md`;
butir di sini adalah kontraknya. Aplikasi **belum layak publish**
selama ada butir FAIL di luar batas platform yang tercatat. Setiap
butir ditandai PASS hanya dengan bukti: `file:line`, tes, atau
tangkapan layar yang dinilai. Headless = visual belum terverifikasi,
dinyatakan apa adanya.

### Token & tema
- [ ] Hanya satu tema Hutan Malam terdaftar; tidak ada pemilih tema,
      varian terang, atau style setengah jadi yang bisa dipilih.
- [ ] Semua nilai §2.1–2.2 persis di token Global; grep guard nol hex
      mentah / px ajaib / utility teks tetap di `app/` dan `ui/`
      di luar definisi token.
- [ ] Kontras teks utama ≥ 7:1, redup ≥ 4,5:1 terhitung dari hex
      akhir; placeholder jelas lebih ringan dari teks isi.
- [ ] Tiga permukaan tanda tangan §2.3 hadir persis; tidak ada
      dekorasi/glow/foto di luar watermark sidebar.
- [ ] Densitas tiap kontrol dalam ±10% dari §3; tidak ada ukuran
      mobile Material di permukaan desktop.

### Layout & permukaan
- [ ] Kerangka §3.1 persis: titlebar 36, sidebar 272 collapsible
      (220–380, ciut 0, `Ctrl+B`), tab drawer 30, tab dokumen 34,
      grup URL 36, sub-tab 30, split 54/46 (55/45 bawah), status 28.
- [ ] Editor/response berbagi tinggi penuh; satu scroll per daerah;
      tree scroll sampai baris terakhir tanpa tertutup footer.
- [ ] Setiap permukaan §3/§6 diaudit PASS/FAIL dengan bukti:
      titlebar, sidebar+tree, tab drawer, panel Env/Cookie/Riwayat/
      Runner, tab dokumen, baris URL, sub-tab, tabel KV, body/kode,
      auth, script, docs, response (kepala/toolbar/body/headers/
      tests/timeline/examples), WebSocket/SSE/gRPC, Settings, menu,
      dialog, palette, notifikasi, empty-state, status bar.
- [ ] Tidak ada UI mati: setiap tombol/menu/shortcut/label bekerja;
      tidak ada permukaan AI/Git/Mock/tema.

### Aksi & state
- [ ] Matriks aksi §5 terpenuhi per entitas (workspace, collection,
      folder, request, environment) di menu konteks, toolbar, dan
      shortcut; satu `AppAction` per aksi di semua permukaan.
- [ ] Matriks state §7 terpenuhi di komponen bersama; aktivasi
      keyboard Enter/Space + panah di semua baris kustom; disabled
      tidak bisa diaktivasi dan bertooltip alasan; ikon-saja selalu
      bertooltip.
- [ ] Konfirmasi destruktif, rename inline, duplikat/salin/tempel/
      geser/pindah bekerja sesuai §4; galat simpan/import/jaringan
      tampil dan bisa ditindak, tidak ditelan.
- [ ] Fokus: masuk overlay menyimpan fokus, keluar mengembalikan;
      Esc menutup overlay teratas saja; urutan tab logis.

### Data, paritas, kinerja
- [ ] Data v1 (YAML collection/env/settings/history/session) terbuka
      apa adanya; fixture kompatibilitas lulus; kontrak CLI tidak
      berubah.
- [ ] `docs/PARITY.md`: tidak ada baris berstatus tidak jelas —
      semua *sudah di v2 / sengaja dibuang (alasan) / batas platform*.
- [ ] Budget kinerja terukur di mesin Tuan (startup, collection besar,
      response besar, scroll tree/editor) tercatat di
      `docs/PERFORMANCE.md`.
- [ ] `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`
      workspace, build 3 platform hijau; tes model screen + round-trip
      draft editor + round-trip YAML lulus.

### Verifikasi visual
- [ ] Galeri komponen (build debug) menampilkan semua komponen ×
      semua state §7 dalam satu layar dan diaudit.
- [ ] Tangkapan layar per permukaan dinilai Tuan di mesin sendiri;
      daftar yang wajib dilihat: drawer+tree, tab dokumen, baris URL,
      sub-tab, tabel KV, split editor/response, Settings, menu,
      dialog, palette, empty-state, zoom, sidebar ciut, response di
      bawah.
- [ ] Batas platform yang tersisa (mis. styling scrollbar GPUI,
      chrome titlebar per OS, drag-drop tree) tercatat satu per satu
      dengan pengganti yang bekerja — bukan daftar FAIL yang dibiarkan.
