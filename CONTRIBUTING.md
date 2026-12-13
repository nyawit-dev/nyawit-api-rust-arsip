# Kontribusi

Terima kasih sudah mau membantu Nyawit API versi Rust.
Panduan pengguna: [docs/USER-GUIDE.md](docs/USER-GUIDE.md);
status paritas: [docs/PARITY.md](docs/PARITY.md).

## Menyiapkan

```bash
cargo test --workspace --exclude app
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p app
cargo run -p cli -- send GET https://httpbin.org/get
cargo run -p app   # butuh desktop grafis (Wayland/X11/Metal/DirectX)
```

Prasyarat build per OS ada di README ("Dukungan platform").

## Peta modul

```
nyawit-api-rust/
├── app/                  Shell GPUI; src/di.rs composition root,
│                         src/main.rs merakit fitur + dialog/palette,
│                         src/ui.rs status bar & chrome jendela
├── domain/               Domain murni (pola Kotlin, tanpa reqwest/
│   └── src/              tokio/GPUI)
│       ├── model/        data class: models, cookies, websocket,
│       │                 sse, graphql, grpc, scripting, mock, git,
│       │                 ai, pac, dotenv, session, spec, workspace,
│       │                 actions (palette/keybinding)
│       ├── contract/     interface (trait): transport + repository
│       │                 + ScriptEngine
│       ├── service/      AuthService, VariableService,
│       │                 AssertionService, response tools, ...
│       └── usecase/      struct + execute(): SendRequest,
│                         RunCollection, Manage* (data/collection/
│                         workspace/git/ai/openapi), ...
├── core/                 Infrastruktur: implementasi contract domain
│   └── src/
│       ├── repository/   Yaml*Repository di atas file YAML lokal
│       │                 (storage.rs: folder data, migrasi JSON
│       │                 lama, batas history 1000 entri)
│       ├── transport/    ReqwestHttpTransport,
│       │                 TungsteniteWebSocketTransport,
│       │                 TonicGrpcTransport, ReqwestSseTransport,
│       │                 dial proxy CONNECT/SOCKS, TLS CA/mTLS
│       └── service/      token OAuth2, TLS (proxy/CA/mTLS/PAC),
│                         logging, scripting bru.* (QuickJS),
│                         mock server, git CLI, klien AI
└── pkg/
    ├── ui/               Kontrak ThemeStyle + 6 style komponen
    │                     (Material3/Glass/Brutalist/Soft/Terminal/
    │                     MinimalLight), token, ikon vektor,
    │                     komponen bersama (empty/loading/error/
    │                     tooltip/splitter/scroll-area)
    ├── migration/        Konverter format saja: import Postman/
    │                     Bruno (.bru sumber import)/OpenAPI 3/
    │                     Swagger 2/Insomnia v4+v5/WSDL/cURL/
    │                     OpenCollection/ZIP/YAML kita; export
    │                     Postman/YAML/OpenAPI/OpenCollection/HTML
    │                     docs/ZIP; codegen curl/httpie/JS/Python/
    │                     Go/Rust. Hanya bergantung model domain —
    │                     jangan taruh logika transport/UI di sini
    ├── cli/              CLI terminal; src/di.rs composition root
    └── feature/          Satu folder per fitur, UI di src/ui.rs
        ├── collections/  Sidebar pohon collection + settings
        ├── editor/       Editor request HTTP/GraphQL/WS/gRPC
        ├── response/     Panel response + log SSE
        ├── history/      Riwayat request
        ├── environments/ Environment + editor .env
        ├── cookies/      Cookie jar per domain
        ├── websocket/    Panel WebSocket
        ├── grpc/         Panel gRPC
        ├── runner/       Runner collection GUI
        ├── mock/         Mock server (dashboard/route/log)
        └── git/          Git Studio
```

## Aturan

- `cargo fmt --all` dan `cargo clippy --workspace --all-targets
  -- -D warnings` (pedantic) harus bersih; `cargo test --workspace
  --exclude app` dan `cargo check -p app` harus lulus.
- Arah dependensi: `app -> pkg/feature/* -> pkg/ui + domain`,
  `app -> core -> domain`, `pkg/cli -> core + domain`,
  `app/cli/core -> pkg/migration -> domain` (model saja).
  `domain` dan `pkg/ui` tidak bergantung modul internal apa pun.
- UI tinggal di feature (`src/ui.rs` masing-masing); `pkg/ui` hanya
  token tema + primitif generik yang dipakai semua fitur. Komponen
  baru wajib menghormati kontrak `ThemeStyle` (dispatch per style),
  bukan hardcode satu gaya.
- Aturan bisnis baru masuk `domain/` lengkap dengan unit test;
  HTTP/storage baru masuk `core/` sebagai implementasi port domain;
  format file baru masuk `pkg/migration/`.
- Format simpan adalah YAML kita (`*.nyawit.yaml`,
  `*.nyawit-env.yaml`); `.bru` hanya sumber import (keputusan
  pengguna, jangan jadikan format simpan).
- Error memakai tipe `thiserror`, logging memakai `tracing`
  (aktifkan dengan `RUST_LOG=debug`), bukan `println!` di library.
- Komentar di titik penting dalam Bahasa Indonesia; jangan
  mengarang angka performa — ukur dan catat di docs/PERFORMANCE.md.
- Versi mengikuti Semantic Versioning; catat perubahan di
  CHANGELOG.md dan perbarui docs/PARITY.md bila status fitur berubah.
