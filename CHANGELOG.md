# Changelog

Format mengikuti Keep a Changelog, versi mengikuti Semantic Versioning.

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
