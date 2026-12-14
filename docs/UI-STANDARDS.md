# UI Standards — publish gate (v2 reset)

Standar tampilan Nyawit API untuk rebuild v2. Dokumen ini adalah
**publish gate**: aplikasi hanya boleh diklaim layak publish bila semua
baris checklist PASS atau tercatat sebagai batas platform. Baris yang
belum terbukti ditandai **FAIL**, bukan dianggap lulus.

- Kontrak desain: `docs/DESIGN-V2.md` (satu tema Hutan Malam, token
  terukur, pembagian layar, matriks aksi, matriks state). Dokumen ini
  tidak mendefinisikan ulang token; ia mencatat status buktinya.
- Arsitektur: `docs/ARCHITECTURE-V2.md`. Paritas fungsi:
  `docs/PARITY.md`.
- **Reset v2:** audit Ronde 1–7 v1.x (61 PASS / 9 FAIL di v1.4.0)
  **tidak berlaku lagi** untuk UI v2 — lapisan UI ditulis ulang, jadi
  semua baris di bawah mulai dari FAIL/belum terbukti dan hanya naik
  jadi PASS dengan bukti baru (`file:line`, tes, atau tangkapan layar
  yang dinilai). Token Bruno v1 digantikan token Hutan Malam
  DESIGN-V2 §2; tema terang dan multi-style keluar dari cakupan v2
  alpha (satu tema), jadi barisnya dihapus, bukan ditandai PASS.
- Metode tiap ronde: audit kode + grep bukti, kontras dihitung dari
  hex, galeri komponen, tangkapan layar per permukaan. Headless =
  visual belum terverifikasi, dinyatakan apa adanya.

## Vonis gate

**BELUM layak publish** — v2 masih tahap reset/desain; belum ada
permukaan v2 yang terbukti. Hitungan di bawah adalah titik awal gate,
bukan hasil audit implementasi.

| Kelompok checklist | PASS | FAIL |
|---|---|---|
| Token Hutan Malam (DESIGN-V2 §2) | 0 | 8 |
| Layout & permukaan (DESIGN-V2 §3, §6) | 0 | 18 |
| Matriks aksi per entitas (DESIGN-V2 §5) | 0 | 5 |
| Matriks state komponen (DESIGN-V2 §7) | 0 | 6 |
| Data/paritas/kinerja/visual (DESIGN-V2 §8) | 0 | 6 |
| **Total** | **0** | **43** |

## Checklist token (DESIGN-V2 §2)

Nilai persis ada di DESIGN-V2 §2.1–2.2; di sini hanya vonis buktinya.

| Baris | Vonis | Bukti yang dituntut |
|---|---|---|
| Satu tema Hutan Malam; tidak ada pemilih tema/varian terang/style setengah jadi | FAIL | registry style satu implementasi + grep permukaan tema |
| Palet §2.1 persis di token Global (canvas/sidebar/editor/response/surface/raised/hover/selected/border/text/accent/sap/method/status/syntax) | FAIL | definisi token + tes nilai token |
| Kontras: teks utama ≥ 7:1, redup ≥ 4,5:1, placeholder lebih ringan (terhitung: 13,4 / 9,1 / 5,5 / 3,7 : 1 di `editor`) | FAIL | hitungan ulang dari hex akhir di kode |
| Tipografi Inter/JetBrains Mono, skala 11/12/13/14/16/18, bobot 400/500/600, zoom menskalakan semua teks | FAIL | token tipografi + grep nol utility teks tetap |
| Spacing 2/3/4/6/8/10/12/16, radius leaf `6/8/12` + sudut 3, border 1px fokus tidak menebal | FAIL | token spacing/radius dipakai di `ui/`+`app/`, grep guard |
| Tiga permukaan tanda tangan §2.3 (frond spine, leaf-tip Kirim, tapered underline); tanpa glow/foto/dekorasi lain | FAIL | galeri + tangkapan layar |
| Ikon vektor satu set 15 (11–13 kecil) stroke 1,6; kbd mono 10,5 hanya untuk shortcut bekerja | FAIL | katalog ikon + audit tooltip/kbd |
| Nol bypass token: hex mentah/px ajaib di `app/` dan `ui/` di luar definisi token | FAIL | grep guard di CI/review |

## Checklist layout & permukaan (DESIGN-V2 §3, §6)

| Permukaan | Vonis | Spesifikasi yang diuji |
|---|---|---|
| Kerangka akar | FAIL | baris 36/1fr/28, kolom 272/1fr; editor+response berbagi tinggi penuh, satu scroll per daerah |
| Titlebar 36 | FAIL | brand+crumb, palette tengah 430×26 `Ctrl K`, Pengaturan, kontrol jendela, area drag; atau batas platform + toolbar pengganti |
| Sidebar/drawer 272 collapsible | FAIL | tarik 220–380, ciut 0 (`Ctrl+B`), lebar+tab terakhir tersimpan, overlay < 760 |
| Tab drawer 30 | FAIL | Koleksi/Env/Cookie/Riwayat/Runner, tapered underline, `Ctrl+Shift+1..5`, panah |
| Panel Koleksi + tree | FAIL | kepala+filter 28 `Ctrl P`, baris 27, method mono 10/600 lebar 36, frond spine, scroll sampai baris terakhir, empty-state saring |
| Panel Env/Cookie/Riwayat/Runner | FAIL | pola kepala sama, editor env terstruktur + `.env`, form cookie terpisah, riwayat Enter memuat, runner hasil live + Stop |
| Kaki lingkungan (tab Koleksi) | FAIL | kartu env aktif satu sumber dengan chip URL + status bar |
| Tab dokumen 34 | FAIL | folder-tab menyatu, maks 230/min 80, slot tutup 18 tetap, dot dirty `sap`, overflow, menu tab, konfirmasi tutup dirty, empty-state tanpa tab |
| Baris URL grup 36 | FAIL | method+URL satu grup, highlight `{{var}}` `sap`, chip env, Kirim leaf-tip/`Ctrl+Enter`, Stop saat berjalan, tempel cURL |
| Sub-tab editor/response 30 | FAIL | urutan Params/Headers/Body/Auth/Vars/Script/Tests/Docs (+Settings), response Body/Headers/Cookies/Tests/Timeline/Examples, badge/dot, Simpan `Ctrl S` |
| Split editor/response | FAIL | 54/46 kanan, 55/45 bawah, splitter 1px/area 8, min pane, rasio tersimpan, responsif < 1100 |
| Kepala pane + tabel KV + kode | FAIL | kepala 36, chip status + metrik, toolbar satu baris + overflow, KV grid baris 32 edit inline, kode mono 12,5/1,62 nomor baris 44 |
| Status bar 28 | FAIL | env/workspace/simpan/spacer/posisi response/zoom/`Ctrl K`; env tidak terpotong; galat simpan tampil |
| Settings (nested navigator) | FAIL | Umum/Tampilan/Pintasan/Proxy/Sertifikat/Cache/Tentang, kepala+kaki Simpan sticky, kustomisasi shortcut, tanpa AI/Beta/tema |
| WebSocket/SSE/gRPC | FAIL | sub-screen dokumen, log/hasil flex penuh tanpa cap, Connect/Stop, tutup tab membatalkan sesi |
| Overlay/menu/dialog/palette/notifikasi | FAIL | satu host, stack=Esc, fokus simpan/kembali, menu item 28 satu sistem, dialog lebar diminta, palette kelompok hasil, notifikasi tidak menggeser layout |
| Empty/loading/galat | FAIL | satu komponen empty-state semua daftar §6.4, loading/galat tidak menggeser layout, import file rusak = peringatan per file |
| Bahasa UI | FAIL | Bahasa Indonesia satu bahasa, istilah Bruno dipertahankan, sentence case |

## Checklist matriks aksi (DESIGN-V2 §5)

Setiap entitas PASS hanya bila **seluruh** baris matriksnya ada di menu
konteks, toolbar, dan shortcut yang ditandai, dari satu `AppAction`
yang sama, dan teruji (tes model + uji manual tercatat).

| Entitas | Vonis | Cakupan |
|---|---|---|
| Workspace | FAIL | beralih/baru/rename/overview+variabel/docs/pindah collection/buka folder/hapus |
| Collection | FAIL | request+folder baru, impor, expand/collapse(+semua), runner, pengaturan, docs, rename, duplikat, salin/tempel, geser, pindah workspace, ekspor, sinkron OpenAPI, hapus |
| Folder | FAIL | request+subfolder baru, expand/collapse, runner, pengaturan warisan, docs, rename, duplikat, salin/tempel, geser, pindah, ekspor, hapus (isi ke induk) |
| Request | FAIL | buka idempoten, kirim/stop, simpan(+sebagai/semua), rename, duplikat, salin/tempel, salin cURL/kode, geser, pindah, tag, example, ekspor, tab (tutup/lainnya/kanan/baru/reopen/siklus), hapus |
| Environment | FAIL | aktifkan/baru/edit/rename/duplikat/intip secret/impor/ekspor/nonaktifkan/hapus, sama di 4 permukaan pemilih |

Aturan §4 ikut diuji bersama matriks: menu konteks = tombol `…`,
toolbar bertooltip, shortcut hanya saat fokus entitas (global
bertanda †), konfirmasi destruktif menyebut nama+isi+akibat, rename
inline, nonaktif bertooltip alasan, shortcut kustom tercermin di
menu/tooltip/palette.

## Checklist matriks state komponen (DESIGN-V2 §7)

| Baris | Vonis | Bukti yang dituntut |
|---|---|---|
| Default/hover/pressed di komponen bersama | FAIL | renderer `ui/` + galeri komponen |
| Focus-visible: `tab_index` + ring aksen, urutan tab logis | FAIL | audit fokus per permukaan + galeri |
| Disabled: opacity 0,45, tanpa hover/klik, tooltip alasan | FAIL | parameter disabled di semua komponen + tes aktivasi |
| Selected flat + bentuk/bobot (bukan hanya warna) | FAIL | tree/tab/segmented di galeri |
| Aktivasi keyboard Enter/Space + panah, termasuk baris kustom tree/env/cookie/method/tab | FAIL | tes komponen/screen + uji keyboard tercatat |
| Kursor pointer, tooltip ikon-saja, hit target ≥ 24 (pengecualian tercatat × tab 18, checkbox 14 dalam sel 32) | FAIL | audit ikon/tooltip + ukuran |

Satu sistem komponen: helper lokal yang melewati `ui/` adalah FAIL
baris terkait sampai dipromosikan atau dihapus.

## Checklist data, paritas, kinerja, visual (DESIGN-V2 §8)

| Baris | Vonis | Bukti yang dituntut |
|---|---|---|
| Data v1 terbuka apa adanya; kontrak CLI tidak berubah | FAIL | fixture kompatibilitas Fase 0 + tes round-trip YAML + integrasi CLI |
| Paritas: tidak ada baris `PARITY.md` berstatus tidak jelas | FAIL | audit paritas baris demi baris (sudah di v2 / dibuang+alasan / batas platform) |
| Tidak ada UI mati (termasuk sisa AI/Git/Mock/tema) | FAIL | grep + audit permukaan |
| Budget kinerja terukur di mesin Tuan | FAIL | angka di `docs/PERFORMANCE.md` (startup, collection besar, response besar, scroll) |
| Gate kode hijau | FAIL | `cargo fmt --check`, clippy `-D warnings`, `cargo test`, build 3 platform |
| Visual terverifikasi Tuan | FAIL | tangkapan layar per permukaan dinilai di mesin sendiri; headless tidak bisa PASS baris ini |

## Batas platform yang diantisipasi (dicatat, bukan FAIL diam-diam)

Baris berikut hanya boleh keluar dari hitungan FAIL bila terbukti
batas GPUI/OS saat implementasi dan penggantinya bekerja; sampai
terbukti, statusnya tetap FAIL di checklist di atas.

1. **Styling scrollbar** — GPUI 0.3 mungkin tidak menyediakan
   lebar/thumb/hover; pengganti: scrollbar overlay bawaan.
2. **Chrome titlebar kustom 36 per OS** — bila tidak diizinkan,
   titlebar native + toolbar 36 berisi palette/crumb/pengaturan.
3. **Drag-drop tree** — bila tidak matang, geser naik/turun + menu
   "Pindah ke…" + panah keyboard yang setara fungsi.

## Cara memperbarui gate ini

Setiap ronde (UI/UX → Development → Review → QA): audit ulang baris
FAIL, ubah vonis hanya dengan bukti `file:line`/tes/tangkapan layar,
perbarui hitungan di tabel vonis, laporkan **dikerjakan / kendala /
next**, dan jangan klaim publishable selama FAIL > 0 di luar batas
platform yang tercatat di atas. Perubahan token/layout/aksi/state
diubah dulu di `docs/DESIGN-V2.md`, baru statusnya dinilai di sini —
kedua dokumen tidak boleh berbeda spesifikasi.
