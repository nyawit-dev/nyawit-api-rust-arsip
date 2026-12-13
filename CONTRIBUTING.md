# Kontribusi

Terima kasih sudah mau membantu Nyawit API versi Rust.

## Menyiapkan

```bash
cargo test --workspace
cargo run -p cli -- send GET https://httpbin.org/get
cargo run -p app   # butuh desktop grafis (Wayland/X11/Metal/DirectX)
```

## Aturan

- `cargo fmt --all` dan `cargo clippy -- -D warnings` harus bersih.
- Struktur: `app/` shell, `core/` infrastruktur, `domain/` murni,
  `pkg/{ui,cli,feature/*}` package bersama dan fitur.
- Arah dependensi: `app -> pkg/feature/* -> pkg/ui + domain`,
  `app -> core -> domain`, `pkg/cli -> core + domain`.
  `domain` dan `pkg/ui` tidak bergantung modul internal apa pun.
- UI tinggal di feature (`src/ui.rs` masing-masing); `pkg/ui` hanya
  token tema + primitif generik yang dipakai semua fitur.
- Aturan bisnis baru masuk `domain/` lengkap dengan unit test;
  HTTP/storage baru masuk `core/` sebagai implementasi port domain.
- Error memakai tipe `thiserror`, logging memakai `tracing`
  (aktifkan dengan `RUST_LOG=debug`), bukan `println!` di library.
- Versi mengikuti Semantic Versioning; catat perubahan di CHANGELOG.md.
