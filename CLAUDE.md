# Textpad development notes

Textpad is a public, MIT-licensed Markdown editor built with Tauri 2, SvelteKit,
TypeScript and Ace. It is distributed through GitHub Releases. Write code comments,
UI text, documentation, commits and pull requests in English.

## Development and verification

- Install dependencies with `CI=true pnpm install --frozen-lockfile`.
- Run `pnpm check`, `pnpm test`, `pnpm build` and
  `cargo test --manifest-path src-tauri/Cargo.toml` before submitting changes.
- `pnpm test` also checks installation rollback and bundled notices. It installs the
  pinned cargo-about from crates.io when needed, then builds the frontend to audit dependencies.
- Keep the version in package.json, src-tauri/Cargo.toml, Cargo.lock and
  src-tauri/tauri.conf.json aligned. `node scripts/check-versions.mjs` checks them.
- Changes on main with a new version trigger the signed and notarized macOS release.
- When adding or updating dependencies, run `pnpm notices` and commit
  THIRD-PARTY-NOTICES.txt. Install the cargo-about version pinned in
  scripts/generate-third-party-notices.sh. `pnpm notices --check` detects drift.
- Use `pnpm local-deploy` to build, sign, notarize, staple and install locally.
  It requires Cyberneura's Developer ID certificate and the `cyberneura-notary`
  Keychain profile; it fails before building if notarization credentials are absent.

## User data and settings

User files live in `$HOME/.config/textpad/`; current.md is the active scratch note,
with saved notes in histories/ and settings in config.yaml. Never access real user
settings during development or screenshots. Launch test instances with an isolated
home directory and synthetic text. Do not run AI or credential override commands
using a user's configuration.

`config.rs` owns configuration loading. Keys use snake_case; old uppercase keys
are normalized before merging. Local values win over uppercase duplicates.
`config_override_command` runs without a shell, with Homebrew on PATH and a
60-second timeout; fetched YAML wins over local YAML. Success is cached until the
local file changes, and failure is cached for 60 seconds. The fetched YAML cannot
supply another override command. Frontend-only display settings are read locally
without running the command, so editor startup does not wait for 1Password.

Settings commands return only whether secrets are set, never their values. Settings
load/save does not run the override command unless explicitly requested. Keys from
the override are read-only; local-only fields remain editable. Saving patches only
changed fields, preserves symlink targets, checks file permissions and uses an atomic
write. Dropping YAML comments requires confirmation and a one-time .bak copy.

## Editing and shutdown

Menu Quit and confirmed Command+Q emit textpad-quit-requested. The frontend uses
closeAfterSaving and finish_close; preserve this path so failed saves keep the app
open. The native macOS event monitor consumes Command+Q before menu handling,
ignores held-key repeats and does not stack a quit prompt behind another sheet.
Auxiliary About/license windows must close with the main editor.

The updater is manual only, through Check for Updates…. Preserve the signed-version
requirement and the existing save-before-restart path in update.rs. Release-only
updater artifacts are enabled by tauri.release.conf.json. Do not change updater keys.

## Feature implementation notes

- Ace renders text itself, so OS spellcheck does not apply. nspell and dictionary-en
  are bundled and loaded lazily. Pure tokenization tests live in tests/spellcheck.test.mts.
  Check only visible rows plus 20 rows on each side; debounce by 300 ms. Ignore code,
  URLs, paths, long lines and words longer than 30 characters for suggestions.
- History summaries use `fm respond`, then explicitly configured OpenAI credentials.
  Never send notes to another provider as an implicit fallback. Summaries are cached
  in history-summaries.json, generated with concurrency two and not retried after failure
  until restart. The frontend receives history-summary-generated events.
- Speech recognition is native macOS Speech/AVFoundation. Microphone use in hardened
  builds requires the audio-input entitlement.
- External files arrive from command-line paths or macOS Opened events. Queue the
  last path until frontend listeners are ready, then load it. Reject binary files.
- File permissions are scoped in src-tauri/capabilities/default.json. Auxiliary info
  windows have a separate capability without filesystem/clipboard permissions.

## Icons

Keep the artwork and layout under resources/app-icons. Follow its README to run
scripts/prepare-macos-icons.swift and scripts/macos-icon.swift. Preserve per-size
padding, sRGB metadata, the ARGB small-icon ICNS and Assets.car. Do not replace the
outputs with tauri icon or iconutil. Windows/Linux assets are separate.
