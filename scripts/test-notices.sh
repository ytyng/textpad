#!/usr/bin/env bash
# The existing PR test job runs pnpm test, so no separate workflow is needed.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^CARGO_ABOUT_VERSION=//p' scripts/generate-third-party-notices.sh)
if [[ "$(cargo about --version 2>/dev/null || true)" != "cargo-about $version" ]]; then
  cargo install cargo-about --version "$version" --locked --features cli
fi
bash scripts/generate-third-party-notices.sh --check
