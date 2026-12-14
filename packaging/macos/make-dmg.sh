#!/usr/bin/env bash
set -euo pipefail
version="${1:?versi tanpa awalan v, contoh 1.0.1}"
app_bin="${2:-target/release/nyawit-api}"
cli_bin="${3:-target/release/nyawit-api-cli}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
bundle="$stage/Nyawit API.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m755 "$app_bin" "$bundle/Contents/MacOS/nyawit-api"
install -m755 "$cli_bin" "$bundle/Contents/MacOS/nyawit-api-cli"
install -m644 "$root/packaging/assets/nyawit-api.png" \
  "$bundle/Contents/Resources/nyawit-api.png"
cat > "$bundle/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Nyawit API</string>
<key>CFBundleDisplayName</key><string>Nyawit API</string>
<key>CFBundleIdentifier</key><string>dev.nyawit.api</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleExecutable</key><string>nyawit-api</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
ln -s /Applications "$stage/Applications"
mkdir -p "$root/dist"
hdiutil create -volname "Nyawit API ${version}" -srcfolder "$stage" \
  -ov -format UDZO "$root/dist/nyawit-api-${version}-macos-arm64.dmg"
