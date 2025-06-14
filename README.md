# TextPad

シンプルで使いやすいMarkdownテキストエディタ

## 概要

TextPadは、Tauri + SvelteKit + TypeScriptで構築されたクロスプラットフォーム対応のMarkdownエディタです。
ホームディレクトリの `.textpad` フォルダにファイルを自動保存し、シンプルで直感的な操作でテキスト編集ができます。

## 主な機能

- 📝 Markdown対応のテキストエディタ（Ace Editor使用）
- 💾 自動保存機能（編集から2秒後に自動保存）
- 📋 クリップボードへのコピー機能
- 📁 ファイル一覧表示・切り替え機能
- 🆕 新規ファイル作成機能（UUID7ベースのファイル名）
- 🌓 システムのダークモード自動対応
- ⌨️ キーボードショートカット対応
  - `Cmd+N`: 新規ファイル作成
  - `Shift+Cmd+C`: クリップボードにコピー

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
$HOME/.textpad/
├── current.md          # 現在編集中のファイル
├── 01976e7a-xxxx.md   # UUID7形式のファイル名
└── ...
```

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

## ライセンス

MIT License

## 作成者

ytyng

---

🤖 Generated with [Claude Code](https://claude.ai/code)