#!/usr/bin/env bash
set -euo pipefail
version="${1:?versi tanpa awalan v, contoh 1.0.1}"
app_bin="${2:-target/release/nyawit-api}"
cli_bin="${3:-target/release/nyawit-api-cli}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"
mkdir -p "$stage/DEBIAN" "$stage/usr/bin" \
  "$stage/usr/share/applications" \
  "$stage/usr/share/icons/hicolor/512x512/apps" \
  "$stage/usr/share/doc/nyawit-api"
install -m755 "$app_bin" "$stage/usr/bin/nyawit-api"
install -m755 "$cli_bin" "$stage/usr/bin/nyawit-api-cli"
install -m644 "$root/packaging/assets/nyawit-api.png" \
  "$stage/usr/share/icons/hicolor/512x512/apps/nyawit-api.png"
install -m644 "$root/README.md" "$root/LICENSE" "$stage/usr/share/doc/nyawit-api/"
cat > "$stage/usr/share/applications/nyawit-api.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Nyawit API
Comment=Local-first API IDE and testing environment
Exec=nyawit-api
Icon=nyawit-api
Terminal=false
Categories=Development;
EOF
cat > "$stage/DEBIAN/control" <<EOF
Package: nyawit-api
Version: ${version}
Section: devel
Priority: optional
Architecture: amd64
Maintainer: Nyawit Dev <nyawit-dev@users.noreply.github.com>
Depends: libwayland-client0, libxkbcommon0, libvulkan1, libfontconfig1, libx11-6, libxcb1
Description: Local-first API IDE and testing environment
 Nyawit API is a fast, local-first desktop app and CLI for building,
 sending, and testing API requests.
EOF
find "$stage" -type d -exec chmod 755 {} +
mkdir -p "$root/dist"
dpkg-deb --build --root-owner-group "$stage" \
  "$root/dist/nyawit-api_${version}_amd64.deb"
