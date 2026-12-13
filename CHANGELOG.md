# Changelog

Format mengikuti Keep a Changelog, versi mengikuti Semantic Versioning.

## [0.3.0] - 2026-12-14

### Added
- Auth lengkap: Inherit (collection), Digest (MD5/SHA-256),
  OAuth 1.0 HMAC-SHA1, OAuth 2.0 (client-credentials, password,
  authorization-code + implicit via URL otorisasi dan paste
  code/token, refresh otomatis, token store lokal), AWS SigV4,
  WSSE, Akamai EdgeGrid, NTLMv2 (handshake type1/type3 manual).
  Signing murni di domain dengan vektor uji; editor Auth
  men-cycle semua jenis dengan field-nya; CLI flag untuk semua.
- Auth tingkat collection (editor di sidebar, import/export
  Postman, resolusi inherit di GUI dan CLI run).
- Cookie jar: kirim/simpan otomatis per domain/path, persisten
  `~/.nyawit-api/cookies.json`, fitur GUI CRUD, CLI
  `cookies list/clear/add/delete` dan `--disable-cookies`.
- Proxy manual (http/https/socks5) + bypass + mode system,
  CA kustom PEM bundle, sertifikat klien mTLS per host
  (PEM, PEM key terenkripsi, PKCS#12 modern PBES2-AES dan legacy)
  di Settings GUI dan flag CLI.
- Redirect diikuti manual per hop agar cookie/auth benar.

## [0.2.0] - 2026-12-13

### Added
- Auth Bearer/Basic/API Key (header/query) di domain, core, editor, CLI.
- Body JSON/raw/form URL-encoded/multipart file/GraphQL.
- Tab request banyak + shortcut Ctrl+Enter/S/T/W, indikator dirty.
- Fitur History dan Environments (UI sendiri per feature).
- Import/export Postman Collection v2.1 (CLI + sidebar).
- Syntax highlighting JSON response + toggle Pretty/Raw,
  indikator validasi JSON di editor.
- Settings persisten: timeout, redirect, verifikasi TLS.
- Tab Params tersinkron dengan URL; method HEAD/OPTIONS.

## [0.1.0] - 2026-12-13

### Added
- nyawit-core: mesin HTTP async, model request/response/collection/
  environment, substitusi `{{variabel}}`, assertion, penyimpanan
  JSON local-first, riwayat.
- nyawit-cli: `send`, `run` collection + environment, `history`,
  exit code untuk CI.
- nyawit-ui: base package token tema obsidian/cyan (DESIGN.md) dan
  komponen GPUI custom.
- nyawit-app: antarmuka GPUI Sidebar -> Tabs -> Editor -> Response
  dengan status bar dan dropdown method custom.
