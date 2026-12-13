# Nyawit API (Rust)

Penguji API local-first seperti Postman, ditulis ulang penuh dengan Rust.
Antarmuka desktop memakai **GPUI**, framework UI-nya editor Zed.
Proyek ini sekaligus kendaraan belajar Rust: komentar di titik-titik
penting ditulis dalam Bahasa Indonesia.

## Struktur modul

```
nyawit-api-rust/
├── app/                  Shell GPUI: jendela + composition root saja
├── core/                 Infrastruktur: mesin HTTP, storage lokal, logging
├── domain/               Domain murni: model, assertion, use case, port
└── pkg/
    ├── ui/               Token tema + primitif generik bersama
    ├── cli/              CLI terminal (send/run/history)
    └── feature/
        ├── collections/  Fitur sidebar collection (+ ui-nya sendiri)
        ├── editor/       Fitur editor request (+ ui-nya sendiri)
        └── response/     Fitur panel response (+ ui-nya sendiri)
```

| Modul | Isi | Konsep Rust yang dipelajari |
|---|---|---|
| `domain/` | Model Request/Response/Collection/Environment, substitusi `{{variabel}}`, assertion, use case, port (trait HTTP & repository). Tanpa reqwest/tokio/GPUI | struct/enum, ownership & borrowing, trait sebagai kontrak, serde, unit test |
| `core/` (paket `nyawit-core`) | Implementasi port domain: mesin HTTP reqwest + tokio, penyimpanan JSON lokal, logging tracing | async/await, `Result` + `?`, implementasi trait crate lain |
| `pkg/ui/` | Token tema obsidian/cyan dari DESIGN.md (warna, tipografi, spacing, radius) + primitif generik: tombol, text field, panel | memisahkan desain bersama dari fitur |
| `pkg/feature/collections/` | Sidebar pohon collection, badge method, item tree — UI-nya sendiri di `src/ui.rs` | entity GPUI, `EventEmitter` |
| `pkg/feature/editor/` | Editor method/URL/headers/body, dropdown method, tab — UI-nya sendiri di `src/ui.rs` | state + `cx.notify()`, keyboard, focus |
| `pkg/feature/response/` | Viewer response mono — UI-nya sendiri di `src/ui.rs` | render dari state |
| `pkg/cli/` | Kirim request / jalankan collection dari terminal, cocok untuk CI | parsing argumen, `ExitCode`, `#[tokio::main]` |
| `app/` | Shell: merakit fitur, menghubungkan event, status bar (`src/ui.rs`) | composition root, background executor |

### Aturan UI

**UI tinggal di feature; `pkg/ui` hanya yang dipakai bersama.**
Setiap feature memiliki `src/ui.rs` sendiri untuk komponen khasnya
(item tree collection, dropdown method, tab editor, viewer response).
`pkg/ui` hanya berisi token tema dan primitif yang benar-benar generik
(tombol, text field, panel). Komponen baru masuk `pkg/ui` hanya kalau
dipakai semua fitur; kalau hanya satu fitur, tinggal di fitur itu.

Arah dependensi satu arah:

```
app -> pkg/feature/* -> pkg/ui + domain
app -> core -> domain        (core mengimplementasikan port domain)
pkg/cli -> core + domain
domain -> (tidak ada modul internal)
pkg/ui -> (tidak ada modul internal)
```

Data tersimpan lokal di `~/.nyawit-api/` (`collections/`, `environments/`,
`history.json`). Folder bisa diganti lewat env `NYAWIT_API_HOME`.

## Fitur v1

- Method GET/POST/PUT/PATCH/DELETE, header bebas, body JSON
- Variabel environment `{{baseUrl}}`, `{{token}}`, dst.
- Collection tersimpan sebagai JSON, bisa dijalankan sekaligus
- Assertion: status, body mengandung teks, JSON path sama dengan nilai
- Riwayat request, waktu respons (ms) dan ukuran (byte)

## Menjalankan CLI

```bash
cargo run -p cli -- send GET https://httpbin.org/get --assert-status 200
cargo run -p cli -- send POST https://httpbin.org/post --body '{"a":1}'
cargo run -p cli -- run examples/collection.json --env examples/environment.json
cargo run -p cli -- history
```

Exit code 0 kalau semua assertion lulus, 1 kalau ada yang gagal —
siap dipakai di CI.

## Menjalankan aplikasi GPUI

```bash
cargo run -p app
```

Di jendela: klik tombol method untuk mengganti method, Tab berpindah
field (URL → Headers → Body), Enter di field URL atau tombol Kirim
untuk mengirim. Headers ditulis satu per baris `Nama: nilai`.
Klik request di sidebar untuk memuatnya ke editor.

Catatan Linux: GPUI butuh library sistem grafis (Wayland/X11, Vulkan,
fontconfig). Di mesin desktop biasa umumnya sudah ada; di server
headless aplikasi tidak bisa dibuka.

## Tes

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Status verifikasi (jujur)

- `domain` + `core`: 5 unit test lulus (substitusi variabel, assertion,
  JSON path, simpan/muat collection).
- `pkg/cli`: terverifikasi mengirim request sungguhan ke server
  lokal, menjalankan collection + environment + assertion, dan
  mencatat riwayat. Request ke internet dari mesin pengembangan
  ini gagal karena sertifikat proxy lingkungan tidak dikenal
  rustls (`UnknownIssuer`) — bukan bug kode; di jaringan normal
  CLI yang sama bekerja.
- `app` + `pkg/feature/*` + `pkg/ui` (GPUI 0.3 + gpui_platform):
  `cargo check -p app` dan clippy workspace bersih. Menjalankan
  jendelanya butuh desktop grafis, jadi tampilan belum diverifikasi
  visual di mesin headless ini.
- Standar proyek: rustfmt + clippy pedantic bersih, CI GitHub Actions
  (fmt/clippy/test + check GPUI), CONTRIBUTING, CHANGELOG semver,
  error `thiserror`, logging `tracing` (`RUST_LOG=debug`),
  feature flag `socks` di core.

## Roadmap belajar

1. Baca `domain/src/models.rs` — ownership dan borrowing.
2. Baca `domain/src/ports.rs` — trait sebagai kontrak (dependency inversion).
3. Baca `core/src/engine.rs` — async/await dan error handling.
4. Baca `domain/src/assertions.rs` — enum dengan data dan `match`.
5. Ubah CLI di `pkg/cli/src/main.rs`: tambah opsi `--timeout`.
6. Baca `pkg/feature/editor/src/lib.rs` — state, event, dan render GPUI.
7. Baca `app/src/main.rs` — bagaimana shell merakit fitur.
8. Tantangan: fitur baru `pkg/feature/history/` dengan UI-nya sendiri,
   simpan collection dari UI, editor teks dengan kursor.
