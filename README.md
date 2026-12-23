# TextPad

A simple and easy-to-use Markdown text editor

## Overview

TextPad is a cross-platform Markdown editor built with Tauri + SvelteKit + TypeScript.
It automatically saves files to the `.config/textpad` folder in your home directory, providing a simple and intuitive text editing experience.

## What it can do

- Keep a scratch note with automatic saving and browse earlier notes in the Files sidebar.
- Check English spelling and accept suggested corrections inside the editor.
- Complete a draft with AI, translate between Japanese and English, or clean pasted text.
- Dictate text on macOS and read it aloud with browser voices or Gemini TTS.

See [the feature guide](docs/features.md) for usage details.

## Features

- 📝 Markdown-enabled text editor (using Ace Editor)
- 💾 Auto-save feature (saves automatically 2 seconds after editing)
- 📋 Copy to clipboard
- 📁 Files sidebar with previews and direct editing of saved files
- 🆕 New file creation (UUID7-based filenames)
- 🌓 Automatic dark mode (follows system settings)
- 🔄 Check for Updates… in the Textpad menu: downloads, verifies and installs a signed update from GitHub Releases, then restarts after saving your text (no automatic checks)

### 🤖 AI Features (Google Gemini / Anthropic Claude Integration)
- **AI Suggestions**: Real-time text completion
- **Translation**: Bidirectional Japanese ⇔ English translation
- **Text-to-Speech**: High-quality speech synthesis (Gemini TTS)

### 🎤 Voice Features
- **Voice Input**: Uses macOS Speech Recognition
- **Text-to-Speech**: Browser voice / Gemini TTS selectable
- **Auto Language Detection**: Supports mixed Japanese/English text

### ⌨️ Keyboard Shortcuts
- `Cmd+Q`: Confirm quitting, then save and quit; press it again or choose Quit to confirm
- `Cmd+N`: Create new file
- `Shift+Cmd+C`: Copy to clipboard
- `Cmd+Enter`: Ask AI
- `Tab`: Accept AI suggestion
- `Option+Enter`: Manually trigger AI suggestion

## Tech Stack

- **Frontend**: SvelteKit + TypeScript + Tailwind CSS
- **Backend**: Rust + Tauri v2
- **Editor**: Ace Editor
- **Icons**: Bootstrap Icons
- **File Management**: UUID7-based filenames

## Development Setup

### Prerequisites

- Node.js (v18 or later recommended)
- Rust (latest stable version)
- Tauri CLI

### Installation

1. Clone the repository
```bash
git clone https://github.com/ytyng/textpad.git
cd textpad
```

2. Install dependencies
```bash
pnpm install
```

3. Start development server
```bash
pnpm run tauri dev
```

### Build

To create a production build:

```bash
pnpm run tauri build
```

Build artifacts are generated at:
- macOS: `src-tauri/target/release/bundle/macos/Textpad.app`
- DMG: `src-tauri/target/release/bundle/dmg/Textpad_<version>_aarch64.dmg`

## Install locally on macOS

Choose **Build and install locally** in j-menu, or run `pnpm local-deploy`.
This requires the Cyberneura Developer ID certificate and the `cyberneura-notary`
Keychain profile. The script checks credentials before building, notarizes and
staples the app, verifies it with Gatekeeper, then installs it in `/Applications`.
It stages the app on the destination volume and restores the previous version
if replacement fails. It does not stop a running Textpad. Restart it from the menu
after installation. `DEST_DIR` and `NOTARY_PROFILE` can select another destination
or existing Keychain profile.

## File Storage Location

Files created and edited in TextPad are saved at:

```
$HOME/.config/textpad/
├── current.md          # Currently editing file
├── 01976e7a-xxxx.md   # UUID7 format filenames
├── config.yaml         # Configuration file (optional)
└── ...
```

## Configuration (config.yaml)

TextPad reads configuration from `~/.config/textpad/config.yaml`. Currently supported settings:

Keys are lowercase (`snake_case`). Older uppercase keys such as `ANTHROPIC_API_KEY` are still accepted and treated as their lowercase form. If both forms are in the same file, the lowercase one wins.

### memento Integration

To use the memento save feature, configure your API token:

```yaml
d_ytyng_api_token: "your-api-token"
```

### AI Feature Settings

To use AI features (suggestions, translation, TTS) with Google Gemini or Anthropic Claude:

```yaml
# Anthropic API Key (for Claude)
anthropic_api_key: "your-anthropic-api-key"

# Google Gemini API Key (for TTS and optional LLM)
google_gemini_api_key: "your-gemini-api-key"

# LLM Provider selection (default: anthropic)
# "anthropic": Use Claude Haiku 4.5 (fast, low-cost)
# "gemini": Use Google Gemini 2.5 Flash
llm_provider: "anthropic"

# Auto-completion toggle (default: true)
auto_completion_enabled: true
```

**How to use AI features**:
- **AI Suggestions**: Suggestions appear automatically while typing (1-second debounce)
- **Translation**: Use the "Translate" button for Japanese ⇔ English bidirectional translation
- **Text-to-Speech**: Use the "Read" button (right-click to select method)
  - Browser Voice: Standard Web Speech API
  - Gemini TTS: High-quality AI speech synthesis
- **Voice Input**: Use the microphone button to convert speech to text
- **Ask AI**: Press `Cmd+Enter` to ask AI about the editor content

### Editor Settings

```yaml
# Show whitespace characters (default: true)
# space -> "·", tab -> "—", line end -> "¬", end of file -> "¶"
show_invisibles: true
```

### Loading Settings from 1Password (config_override_command)

You can keep secrets out of `config.yaml` by adding a command whose stdout is YAML:

```yaml
config_override_command: op read "op://development/textpad/config-yaml"
```

- The fetched YAML is merged into the local `config.yaml`. Values from the command win.
- The command runs without a shell, so pipes, redirects, and `$VAR` expansion are not available.
  `/opt/homebrew/bin` and `/usr/local/bin` are added to `PATH` so that `op` can be found when TextPad is launched from Finder.
- A `config_override_command` inside the fetched YAML is ignored (no recursion).
- `auto_completion_enabled` and `show_invisibles` are always read from the local `config.yaml`. The command is not run for them, so the editor opens without waiting for 1Password.
- The merged result is cached. It is reloaded when the local `config.yaml` changes, but changes on the command side (e.g. in 1Password) need an app restart.
- If the command fails, AI features and memento return the error, and it is retried after 60 seconds (to avoid repeated 1Password prompts while typing).
- The command times out after 60 seconds.


## Developer Information

### Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/)
- [Svelte](https://marketplace.visualstudio.com/items?itemName=svelte.svelte-vscode)
- [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode)
- [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

### Project Structure

```
textpad/
├── src/                    # SvelteKit frontend
│   ├── lib/
│   │   ├── components/     # Svelte components
│   │   ├── stores/         # Store management
│   │   └── utils/          # Utility functions
│   └── routes/             # Page routing
├── src-tauri/              # Tauri backend
│   ├── src/                # Rust source code
│   ├── icons/              # Application icons
│   └── capabilities/       # Permission settings
└── static/                 # Static files
```

### Key Dependencies

- `@tauri-apps/plugin-clipboard-manager`: Clipboard operations
- `@tauri-apps/plugin-fs`: File system operations
- `@tauri-apps/plugin-dialog`: Dialog operations
- `ace-builds`: Code editor
- `uuidv7`: UUID v7 generation
- `tailwindcss`: CSS framework

## Icon Update Instructions

macOS uses dedicated per-size artwork, an ARGB small-icon ICNS and Assets.car.
The original #444444 background and white pencil are retained. Small @1x images
use about 10% padding inside the background; larger images use 10% transparent
padding outside it. See [generation and verification](resources/app-icons/README.md).

Do not overwrite the macOS outputs with `tauri icon` or `iconutil`: the generator
also preserves sRGB metadata and puts the largest ICNS image first for 1Password.
The shared Windows/Linux images and web favicon are unchanged.

## License

MIT License. See [LICENSE](LICENSE).

## Third-party licenses

Choose **Textpad → Third-Party Licenses** to read bundled license texts offline.
**About Textpad** shows the version and build time in your local time zone.

After adding or updating dependencies, regenerate and commit the notices:

```sh
# Use the version pinned in scripts/generate-third-party-notices.sh.
cargo install cargo-about --version 0.9.3 --locked --features cli
pnpm notices
pnpm notices --check
```

The generator builds the frontend to identify shipped modules, includes CSS/font
licenses and macOS runtime crates, and preserves additional crate NOTICE files.
CI checks the generated file against the committed copy.

See [the standards checklist](docs/desktop-standards.md) for manual verification.

## Author

ytyng

---
