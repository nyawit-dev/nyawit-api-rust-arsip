# Performa & sanity check (v1.0.0)

Angka di bawah **diukur**, bukan perkiraan, pada putaran poles B
(2026-12-14). Ulangi sendiri dengan cara di bagian Metodologi;
angka absolut akan berbeda di mesin lain, urutan besarnya yang
penting.

## Lingkungan ukur

- VM Linux x86_64, 4 vCPU (kuota bersama ±1,5 CPU), RAM 8 GiB.
- Binary CLI **release** (`cargo build --release -p cli`, 20 MiB),
  cache file hangat, median dari 5–11 kali jalan.
- Dataset sintetis: collection YAML 1000 request (339 KiB, folder
  bersarang, header, assertion, tag), `history.yaml` 5000 entri
  (1,3 MiB).

## Hasil

| Operasi | Median | Catatan |
|---|---|---|
| Startup CLI `--help` | **3,3 ms** | RSS puncak ±8,5 MiB |
| `history` dengan 5000 entri | **87 ms** | parse YAML 1,3 MiB; RSS ±31 MiB |
| Import collection 1000 request (parse + ringkasan) | **55 ms** | RSS ±17 MiB |
| Export 1000 request → YAML (muat + serialisasi) | **39 ms** | keluaran 342 KiB |
| Export 1000 request → Postman JSON | **44 ms** | keluaran 407 KiB |
| Codegen curl 1000 request | **28 ms** | |
| Docs HTML 1000 request | **32 ms** | keluaran 717 KiB |
| `run --only` 1 dari 1000 (muat + seleksi plan, koneksi ditolak) | **30 ms** | biaya plan di luar jaringan |
| `run --tags` tanpa cocok (muat + saring 1000) | **28 ms** | |
| Pencarian palette fuzzy, 1000 item | **0,80 ms/query** | 1000 query = 804 ms, tes `bench_palette_seribu_item` (release) |

Kesimpulan: semua operasi lokal di bawah 100 ms bahkan pada
collection/history yang jauh lebih besar dari pemakaian wajar;
yang mendominasi selalu jaringan, bukan aplikasi. Tidak ada
hotspot yang perlu optimasi besar.

## Hotspot yang ditemukan & diperbaiki (v1.0.0)

1. **History tumbuh tanpa batas.** `append_history` membaca +
   menulis ulang seluruh `history.yaml` tiap kiriman, jadi biaya
   per kiriman tumbuh linier selamanya (5000 entri ≈ 87 ms hanya
   untuk parse). Sekarang history dibatasi **1000 entri terbaru**
   (`MAX_HISTORY_ENTRIES` di `core/src/repository/storage.rs`,
   entri tertua dibuang saat append; ada unit test-nya). Biaya
   append terikat dan file tidak membengkak.
2. **Pencarian palette meng-clone semua item cocok.**
   `search_palette` sekarang menyekor tanpa clone dan hanya
   meng-clone `limit` hasil teratas — palette berisi ribuan
   request tetap ±0,8 ms per ketikan.

## Catatan memori

- CLI: RSS ±8,5 MiB saat startup, ±17 MiB memuat collection 1000
  request, ±31 MiB memuat history 5000 entri (sebelum batas 1000
  entri; sesudahnya jauh lebih kecil). Tidak ada cache global yang
  tumbuh: data dimuat per perintah lalu proses selesai.
- GUI (GPUI): tidak terukur di mesin headless ini — jendela butuh
  desktop. Yang sudah dibatasi di kode: render body response maks
  2000 baris, daftar panjang memakai scroll container, splitter
  dan state per tab saja. Panel performa bawaan (devtools)
  menampilkan frame/kirim/monitor CPU-RAM proses untuk cek di
  desktop pengguna.
- Scripting QuickJS berjalan per fase script dan dibuang sesudahnya;
  batas waktu script mencegah loop tak berujung menggantung UI/CLI.

## Metodologi (reproduksi)

```bash
cargo build --release -p cli
# dataset: collection YAML 1000 request + history.yaml 5000 entri
NYAWIT_API_HOME=/tmp/nyawit-bench/home ./target/release/nyawit-api-cli --help
NYAWIT_API_HOME=/tmp/nyawit-bench/home ./target/release/nyawit-api-cli history
./target/release/nyawit-api-cli import big-1000.nyawit.yaml
./target/release/nyawit-api-cli export big-1000.nyawit.yaml --format yaml out.yaml
./target/release/nyawit-api-cli run big-1000.nyawit.yaml --only <satu-request>
cargo test --release -p domain bench_palette -- --ignored --nocapture
```

Ukur median beberapa kali jalan (bukan sekali) dan pisahkan biaya
jaringan dari biaya lokal (mis. `--only` ke port tertutup atau
`--tags` tanpa cocok untuk biaya muat+plan murni).
