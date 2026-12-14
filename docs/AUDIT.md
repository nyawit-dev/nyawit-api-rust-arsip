# Audit Kode Menyeluruh — nyawit-api-rust v1.1.0

Audit 5 AI paralel (shell, pkg/ui, pkg/feature, domain/core/migration/cli,
duplikasi/dead-code), 2026-12-14. Total 51.222 baris Rust, 17 crate.
Pemicu: penilaian pengguna dari tangkapan layar — aplikasi buruk, kode
berantakan. Audit membenarkan: fondasi domain/core/migration sehat
(0 TODO, 0 unwrap produksi, 157 test), tetapi lapisan shell/feature tumbuh
paling cepat dan menanggung hampir semua kekacauan.

## File raksasa

| Baris | File | Severity |
|---:|---|---|
| 6.712 | `app/src/main.rs` (94,9% app; impl Shell ±6.068 baris, 98 method, 77 field) | **kritis** |
| 2.316 | `pkg/cli/src/main.rs` (18 subcommand, 0 test) | tinggi |
| 2.023 | `pkg/feature/editor/src/lib.rs` (EditorView 38 field) | kritis |
| 1.984 | `pkg/feature/collections/src/lib.rs` (render_actions 448 baris) | kritis |
| 1.882 | `domain/src/model/models.rs` | sedang-tinggi |
| 1.833 | `pkg/ui/src/style.rs` | sedang |
| 1.386 | `domain/src/service/auth.rs` | sedang |
| 1.355 | `core/src/transport/grpc.rs` | sedang |
| 1.225 | `pkg/ui/src/components.rs` | sedang |
| 1.132 | `pkg/migration/src/openapi.rs` | sedang |

56× `#[allow(clippy::too_many_lines)]`, ±25 fungsi ≥200 baris
(render_settings 822, render 424/425 mock/response).

## Temuan per area

### Shell app (kritis/tinggi)
- God object: Shell 77 field (10 bool, 22 String buffer, 7 entity) tanpa
  sub-struct per layar; komentar "composition root saja" tidak lagi benar.
- `sidebar_section` dua makna (drawer + router); beta gate berbohong
  (jatuh diam-diam ke editor); tab bar inert di halaman non-workbench.
- 8 flag overlay independen; z-order ≠ urutan Esc; semua priority sama.
- Drawer `All` menumpuk 5 panel, Collections terkubur di bawah .env;
  drawer Home/Devtools kosong, Git/Specs/AI/Mock placeholder sebaris.
- Top bar 8 aksi flex_none; compact baru <1280 padahal default 1280 —
  strip tab menyusut nyaris hilang. Settings dobel (rail + top bar).
- Ruang kosong: panel halaman tak meregang, split editor/response tak
  mengisi viewport, chrome permanen.
- IO `execute_list()` di dalam render (home 2×, specs, env menu).
- 228 clone, propagasi tema diduplikasi 2×, 4× Runtime::new().expect,
  error simpan ditelan `let _ =`.

### pkg/feature (kritis editor/collections)
- 11 feature, 9.057 baris, **0 test**. Editor+collections 47%.
- Tiap View monolit: state+keyboard+codec teks+render satu lib.rs;
  ui.rs kecil/absen (git/mock/runner tanpa ui.rs).
- Hanya editor+mock dropdown overlay; sisanya panel inline menggeser
  layout. Scroll tinggi tetap 640/560/520/420/320 di mana-mana.
- Tiga salinan penuh `Vec<Collection>` (collections/runner/mock);
  setter ganti-vec menghapus seleksi/draft pengguna; identitas indeks.
- Editor mengurai request jadi ±25 String; round-trip load/build rawan
  kehilangan field; examples/auth terduplikasi antar feature.
- Response menghitung ulang pretty/highlight body tiap render tanpa cache;
  editor clone teks aktif tiap keystroke.

### pkg/ui (tinggi kontrak/overlay)
- Kontrak ThemeStyle sebenarnya token-driven (satu macro 6 style), bukan
  komponen per style ala launcher-tv; separuh komponen di luar kontrak;
  proksi identitas style terselubung (border>=3 = Brutalist).
- Primitif overlay ±320 baris **0 pemanggil** — shell menggambar sendiri;
  dua implementasi dropdown hidup berdampingan.
- Tanpa state disabled, fokus kosmetik tanpa tab_index.
- Palet mutasi obsidian 35–44 assignment/style; Glass bocor warisan;
  zoom hanya teks, kotak tetap; ikon format! String per render;
  dead code wrapper lama/dialog/snackbar/token ±600–750 baris potensi.

### domain/core/migration/cli (tinggi jalur ganda)
- Dua orkestrasi: usecase domain vs ScriptedRunner core; CLI bypass
  contract (fungsi bebas WS/SSE/GraphQL, Storage langsung).
- Storage god object + repository tiga lapis (method, trait, wrapper).
- Domain = "semua non-GPUI": keybinding, highlight, tema, parser proto/
  GraphQL/PAC di folder model; Settings campur jaringan+tampilan.
- CLI 2.316 baris 0 test; container DI 12–17 field tak dibaca.
- Error String di mana-mana (171 Result<_,String>).

### Duplikasi/dead code
- Base64 3× semantik beda, slug 4 varian, percent_decode 2× beda,
  dotenv 2×, ThemeStyle vs StyleId ganda + mapping manual.
- set_theme/on_key/Field/field() disalin 11/7/6 feature; 7 wrapper
  section_title; codec teks↔domain di view tanpa test.
- 32 pub nol rujukan, alias Json*/HttpEngine/ports mati, DI field mati.
- Positif: 0 TODO/FIXME, 0 unwrap/panic produksi, 0 kode terkomentar.

## Severity ringkas

| Severity | Temuan |
|---|---|
| kritis | god file/object Shell; editor & collections monolit |
| tinggi | sidebar dua makna; flag overlay; top bar sesak; CLI tanpa test; dua jalur orkestrasi; overlay pkg/ui tak terpakai; kontrak style token-driven |
| sedang | drawer menumpuk; ruang kosong; duplikasi primitif/feature; Storage god object; error String; zoom teks saja |
| rendah | alias mati, penamaan, token tak terpakai |

## Rencana beres-beres (petakan ke UI-MAP §12)

1. ✅ Registry route data + tabel mode→(surface,panel) + halaman beta
   nonaktif + tab bar sembunyi off-workbench (D3/D4).
2. ✅ Pecah file raksasa: main.rs per screen/panel/overlay/service;
   state Shell per screen; editor/collections per tanggung jawab.
3. ✅ Drawer mengikuti rail saja; panel overlay saat ciut (D2); top bar
   overflow menu; konten mengisi jendela.
4. ✅ Overlay stack Vec<Overlay>, satu urutan Esc.
5. ✅ WorkbenchState identitas stabil, buka request idempoten (D5).
6. ✅ Settings nested stack + restore surface/panel/seksi + deep link.
Plus quick win ✅: helper bersama feature di pkg/ui, satukan base64/slug/
percent/dotenv, cache body response, hapus dead code terbukti, adopsi
primitif overlay pkg/ui di shell, state disabled+tab_index.

Kriteria: tak ada file produksi >±600 baris tanpa alasan tertulis;
fungsi render ≤120; perilaku dipertahankan; test hijau tiap tahap.

## Status akhir refactor v1.2.0
Tahap 1-6 + Voyager + quick wins selesai (tanda ✅ di rencana
di atas). Sisa yang disadari belum: CLI 2.316 baris belum
dipecah, kontrak style pkg/ui masih token-driven, dua jalur
orkestrasi domain/core, error String, feature selain
editor/collections masih satu lib.rs, 32 pub nol-rujukan
belum diaudit satu-satu (yang terbukti mati sudah dihapus).
