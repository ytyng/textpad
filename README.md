# TextPad

A simple and easy-to-use Markdown text editor

## Overview

TextPad is a cross-platform Markdown editor built with Tauri + SvelteKit + TypeScript.
It automatically saves files to the `.config/textpad` folder in your home directory, providing a simple and intuitive text editing experience.

## Features

- 📝 Markdown-enabled text editor (using Ace Editor)
- 💾 Auto-save feature (saves automatically 2 seconds after editing)
- 📋 Copy to clipboard
- 📁 File history list & switching
- 🆕 New file creation (UUID7-based filenames)
- 🌓 Automatic dark mode (follows system settings)

### 🤖 AI Features (Google Gemini / Anthropic Claude Integration)
- **AI Suggestions**: Real-time text completion
- **Translation**: Bidirectional Japanese ⇔ English translation
- **Text-to-Speech**: High-quality speech synthesis (Gemini TTS)

### 🎤 Voice Features
- **Voice Input**: Uses macOS Speech Recognition
- **Text-to-Speech**: Browser voice / Gemini TTS selectable
- **Auto Language Detection**: Supports mixed Japanese/English text

### ⌨️ Keyboard Shortcuts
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
git clone <repository-url>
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
- macOS: `src-tauri/target/release/bundle/macos/textpad.app`
- DMG: `src-tauri/target/release/bundle/dmg/textpad_<version>_aarch64.dmg`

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

TextPad icons are created using the memento icon generation tool.

### Icon Generation Steps

1. Generate icon using memento icon tool (ytyng-mcp):

```bash
# Execute in Claude Code
mcp__ytyng-mcp__get_icon_creator_url({
  "pictogram": "edit",
  "background_color": "#444444",
  "pictogram_color": "#ffffff",
  "margin_percent": 10,
  "size": 512,
  "format": "png"
})
```

2. Resize the generated icon to various sizes:

```bash
# Save the 512x512 base icon
curl -o /tmp/new_icon.png "generated-url"
cp /tmp/new_icon.png src-tauri/icons/icon.png

# Resize to each size
sips -z 128 128 /tmp/new_icon.png --out src-tauri/icons/128x128.png
sips -z 256 256 /tmp/new_icon.png --out src-tauri/icons/128x128@2x.png
sips -z 32 32 /tmp/new_icon.png --out src-tauri/icons/32x32.png
```

3. Generate Mac icns file:

```bash
# Create iconset folder
mkdir -p /tmp/icon.iconset

# Place each size
cp src-tauri/icons/32x32.png /tmp/icon.iconset/icon_16x16@2x.png
cp src-tauri/icons/32x32.png /tmp/icon.iconset/icon_32x32.png
sips -z 64 64 /tmp/new_icon.png --out /tmp/icon.iconset/icon_32x32@2x.png
cp src-tauri/icons/128x128.png /tmp/icon.iconset/icon_128x128.png
cp src-tauri/icons/128x128@2x.png /tmp/icon.iconset/icon_128x128@2x.png
cp src-tauri/icons/128x128@2x.png /tmp/icon.iconset/icon_256x256.png
cp src-tauri/icons/icon.png /tmp/icon.iconset/icon_256x256@2x.png
cp src-tauri/icons/icon.png /tmp/icon.iconset/icon_512x512.png
sips -z 1024 1024 /tmp/new_icon.png --out /tmp/icon.iconset/icon_512x512@2x.png

# Generate icns file
iconutil -c icns /tmp/icon.iconset -o src-tauri/icons/icon.icns
```

### Icon Settings

- **Background Color**: `#444444` (medium gray)
- **Icon Color**: `#ffffff` (white)
- **Margin**: 10% (optimized for Mac app display)
- **Pictogram**: `edit` (pencil icon)

## License

MIT License

## Author

ytyng

---
