# TextPad

シンプルで使いやすいMarkdownテキストエディタ

## 概要

TextPadは、Tauri + SvelteKit + TypeScriptで構築されたクロスプラットフォーム対応のMarkdownエディタです。
ホームディレクトリの `.config/textpad` フォルダにファイルを自動保存し、シンプルで直感的な操作でテキスト編集ができます。

## 主な機能

- 📝 Markdown対応のテキストエディタ（Ace Editor使用）
- 💾 自動保存機能（編集から2秒後に自動保存）
- 📋 クリップボードへのコピー機能
- 📁 ファイル一覧表示・切り替え機能
- 🆕 新規ファイル作成機能（UUID7ベースのファイル名）
- 🌓 システムのダークモード自動対応

### 🤖 AI 機能（Google Gemini 連携）
- **AIサジェスト**: リアルタイム文章補完
- **翻訳機能**: 日本語⇔英語の双方向翻訳
- **読み上げ機能**: 高品質な音声合成（Gemini TTS）

### 🎤 音声機能
- **音声入力**: macOS Speech Recognition 使用
- **音声読み上げ**: ブラウザ音声 / Gemini TTS 選択可能
- **言語自動判定**: 日本語・英語混在テキスト対応

### ⌨️ キーボードショートカット
- `Cmd+N`: 新規ファイル作成
- `Shift+Cmd+C`: クリップボードにコピー
- `Cmd+Enter`: AI に質問
- `Tab`: AI サジェスト採用
- `Option+Enter`: 手動でAI サジェスト取得

## 技術スタック

- **フロントエンド**: SvelteKit + TypeScript + Tailwind CSS
- **バックエンド**: Rust + Tauri v2
- **エディタ**: Ace Editor
- **アイコン**: Bootstrap Icons
- **ファイル管理**: UUID7ベースのファイル名

## 開発環境のセットアップ

### 必要な環境

- Node.js (v18以上推奨)
- Rust (最新安定版)
- Tauri CLI

### インストール手順

1. リポジトリをクローン
```bash
git clone <repository-url>
cd textpad
```

2. 依存関係をインストール
```bash
npm install
```

3. 開発サーバー起動
```bash
npm run tauri dev
```

### ビルド

本番用ビルドを作成する場合：

```bash
npm run tauri build
```

ビルド成果物は以下に生成されます：
- macOS: `src-tauri/target/release/bundle/macos/textpad.app`
- DMG: `src-tauri/target/release/bundle/dmg/textpad_0.1.0_aarch64.dmg`

## ファイル保存場所

TextPadで作成・編集されたファイルは以下の場所に保存されます：

```
$HOME/.config/textpad/
├── current.md          # 現在編集中のファイル
├── 01976e7a-xxxx.md   # UUID7形式のファイル名
├── config.yaml         # 設定ファイル（オプション）
└── ...
```

## 設定ファイル (config.yaml)

TextPad は `~/.config/textpad/config.yaml` から設定を読み込みます。現在サポートされている設定項目：

### memento 連携設定

memento への保存機能を利用する場合、API トークンを設定できます：

```yaml
D_YTYNG_API_TOKEN: "あなたのAPIトークン"
```

### AI 機能設定

Google Gemini を使った AI 機能（サジェスト・翻訳・TTS）を利用する場合：

```yaml
GOOGLE_GEMINI_API_KEY: "あなたのGemini APIキー"
AUTO_COMPLETION_ENABLED: true  # 自動補完の有効/無効（デフォルト: true）
```

**AI 機能の使い方**：
- **AIサジェスト**: テキスト入力中に自動的にサジェストが表示（1秒のデバウンス）
- **翻訳機能**: 「翻訳」ボタンで日本語⇔英語の双方向翻訳
- **読み上げ機能**: 「読み上げ」ボタン（右クリックで方式選択）
  - ブラウザ音声: 標準の Web Speech API
  - Gemini TTS: 高品質な AI 音声合成
- **音声入力**: 「🎤」ボタンで音声をテキストに変換
- **AI への質問**: `Cmd+Enter` でエディタ内容を AI に質問

設定ファイルがない場合は、環境変数からも読み込まれます。

## 開発者向け情報

### 推奨IDE設定

- [VS Code](https://code.visualstudio.com/) 
- [Svelte](https://marketplace.visualstudio.com/items?itemName=svelte.svelte-vscode)
- [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode)
- [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

### プロジェクト構成

```
textpad/
├── src/                    # SvelteKitフロントエンド
│   ├── lib/
│   │   ├── components/     # Svelteコンポーネント
│   │   ├── stores/         # ストア管理
│   │   └── utils/          # ユーティリティ関数
│   └── routes/             # ページルーティング
├── src-tauri/              # Tauriバックエンド
│   ├── src/                # Rustソースコード
│   ├── icons/              # アプリケーションアイコン
│   └── capabilities/       # 権限設定
└── static/                 # 静的ファイル
```

### 主要な依存関係

- `@tauri-apps/plugin-clipboard-manager`: クリップボード操作
- `@tauri-apps/plugin-fs`: ファイルシステム操作
- `@tauri-apps/plugin-dialog`: ダイアログ操作
- `ace-builds`: コードエディタ
- `uuidv7`: UUID v7生成
- `tailwindcss`: CSSフレームワーク

## アイコンの更新方法

TextPad のアイコンは memento のアイコン生成ツールを使用して作成されています。

### アイコン生成手順

1. memento のアイコンツール (ytyng-mcp) を使用してアイコンを生成：

```bash
# Claude Code で以下を実行
mcp__ytyng-mcp__get_icon_creator_url({
  "pictogram": "edit",
  "background_color": "#444444",
  "pictogram_color": "#ffffff", 
  "margin_percent": 10,
  "size": 512,
  "format": "png"
})
```

2. 生成されたアイコンを各サイズにリサイズ：

```bash
# 512x512 のベースアイコンを保存
curl -o /tmp/new_icon.png "生成されたURL"
cp /tmp/new_icon.png src-tauri/icons/icon.png

# 各サイズにリサイズ
sips -z 128 128 /tmp/new_icon.png --out src-tauri/icons/128x128.png
sips -z 256 256 /tmp/new_icon.png --out src-tauri/icons/128x128@2x.png
sips -z 32 32 /tmp/new_icon.png --out src-tauri/icons/32x32.png
```

3. Mac 用 icns ファイルを生成：

```bash
# iconset フォルダを作成
mkdir -p /tmp/icon.iconset

# 各サイズを配置
cp src-tauri/icons/32x32.png /tmp/icon.iconset/icon_16x16@2x.png
cp src-tauri/icons/32x32.png /tmp/icon.iconset/icon_32x32.png
sips -z 64 64 /tmp/new_icon.png --out /tmp/icon.iconset/icon_32x32@2x.png
cp src-tauri/icons/128x128.png /tmp/icon.iconset/icon_128x128.png
cp src-tauri/icons/128x128@2x.png /tmp/icon.iconset/icon_128x128@2x.png
cp src-tauri/icons/128x128@2x.png /tmp/icon.iconset/icon_256x256.png
cp src-tauri/icons/icon.png /tmp/icon.iconset/icon_256x256@2x.png
cp src-tauri/icons/icon.png /tmp/icon.iconset/icon_512x512.png
sips -z 1024 1024 /tmp/new_icon.png --out /tmp/icon.iconset/icon_512x512@2x.png

# icns ファイルを生成
iconutil -c icns /tmp/icon.iconset -o src-tauri/icons/icon.icns
```

### アイコン設定について

- **背景色**: `#444444` (ミディアムグレー)
- **アイコン色**: `#ffffff` (白)
- **マージン**: 10% (Mac アプリ表示に最適化)
- **pictogram**: `edit` (ペンシルアイコン)

## ライセンス

MIT License

## 作成者

ytyng

---