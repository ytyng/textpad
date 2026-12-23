#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
CARGO_ABOUT_VERSION=0.9.3
if [[ "$(cargo about --version)" != "cargo-about $CARGO_ABOUT_VERSION" ]]; then
  echo "Install cargo-about $CARGO_ABOUT_VERSION with --locked --features cli." >&2
  exit 1
fi
case "${1:-}" in ''|--check) ;; *) echo 'Usage: pnpm notices [--check]' >&2; exit 2;; esac
# Build to enumerate every browser module, including transitive devDependencies.
TEXTPAD_LICENSE_AUDIT=1 pnpm build
work=$(mktemp -d)
trap 'rm -rf "$work"; rm -f build/license-modules.json' EXIT
cargo metadata --manifest-path src-tauri/Cargo.toml --locked --format-version 1 > "$work/metadata.json"
cargo about generate --manifest-path src-tauri/Cargo.toml --locked --fail --format json > "$work/about.json"
python3 scripts/render-third-party-notices.py "$work" > "$work/notices.txt"
if [[ "${1:-}" == --check ]]; then
  diff -u THIRD-PARTY-NOTICES.txt "$work/notices.txt"
else
  cp "$work/notices.txt" THIRD-PARTY-NOTICES.txt
fi
