#!/bin/sh
# .app をビルド・署名して /Applications に移動する。
# プロジェクト内の .app は定期バッチで消されるため、ビルド後は bundle ディレクトリに残さない。
set -eu

cd "$(dirname "$0")/.."

# 同じ証明書で署名し続けないと、macOS がマイク等の許可をビルドのたびに聞き直す
SIGN_IDENTITY="${SIGN_IDENTITY:-Developer ID Application: Cyberneura K.K. (2YN5TLNQ9J)}"
DEST_DIR="${DEST_DIR:-/Applications}"

product_name="$(node -p "require('./src-tauri/tauri.conf.json').productName")"
bundle="src-tauri/target/release/bundle/macos/${product_name}.app"
dest="${DEST_DIR}/${product_name}.app"

rm -rf "$bundle"
pnpm tauri build --bundles app

# Tauri に署名させると Developer ID では --timestamp と Hardened Runtime が付く。
# timestamp はオフラインだと失敗し、Hardened Runtime は entitlements 無しだとマイク等を黙って塞ぐ。
# どちらも公証のためのもので、ローカル配置には要らない。
codesign --force --deep --timestamp=none --sign "$SIGN_IDENTITY" "$bundle"
codesign --verify --deep --strict "$bundle"

rm -rf "$dest"
mv "$bundle" "$dest"

echo "Deployed: $dest"
codesign -dv --verbose=2 "$dest" 2>&1 | grep '^Authority=' | head -1
echo "If ${product_name} is running, restart it to use the new build."
