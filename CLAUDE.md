# TextPad 開発ノート

## プロジェクト概要

TextPad は Tauri + SvelteKit で構築されたシンプルなテキストエディタアプリやで。

### 注意

このプロジェクトは、 memento との連携機能があるため、public にはしない。

## 開発履歴とトラブル対応

### Tauri パーミッション設定

**問題**: クリップボードへのコピーが失敗する
- エラー: "clipboard-manager.write_text not allowed"
- **解決**: `src-tauri/capabilities/default.json` に `clipboard-manager:allow-write-text` を追加

**問題**: ファイル作成時に "forbidden path" エラー
- エラー: `/Users/ytyng.textpad/...` のような path が生成される
- **原因**: `${home}${TEXTPAD_DIR}` でパス連結時に "/" が抜けてた
- **解決**: `${home}/${TEXTPAD_DIR}` に修正＆ `BaseDirectory.Home` API を使用

### UI/UX 改善

- **メニューバー**: 高さを thin にして、タイトル削除、左寄せに変更
- **エディター**: 0.25rem の padding 追加、ダークモード対応実装
- **背景色**: アプリ起動時の白フラッシュ対策で window 背景を #777 に設定
- **色調**: neutral 系の色に統一（blue tint を排除）

### コマンド集

```bash
# 開発サーバー起動
npm run tauri dev

# 本番ビルド
npm run tauri build

# ビルド成果物の場所
# macOS アプリ: src-tauri/target/release/bundle/macos/Textpad.app
# DMG: src-tauri/target/release/bundle/dmg/Textpad_*.dmg

# ビルド・署名して /Applications に置く
pnpm local-deploy

# 型チェック (エラー 0 を保つ) / ユニットテスト
pnpm check
pnpm test
```

依存が増えたコミットを取り込んだら `pnpm install` する (忘れると build が `Rollup failed to resolve import` で落ちる)。
TTY の無いシェルでは node_modules の作り直しの確認で `ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY` になるので、`CI=true pnpm install` で実行する。

`pnpm local-deploy` (`scripts/local-deploy.sh`) は `.app` をビルドし、Developer ID 証明書で署名して `/Applications` に移動する。プロジェクト内の `.app` は定期バッチで消されるため、常用するビルドはこれで置く。証明書は `SIGN_IDENTITY`、移動先は `DEST_DIR` で変えられる。

### ファイル保存場所

- 保存先: `$HOME/.config/textpad/`
- ファイル名: UUID7 ベース（例: `01976e7a-xxxx.md`）
- 現在編集中: `current.md`
- 設定ファイル: `config.yaml`

### 設定ファイル (config.yaml)

`~/.config/textpad/config.yaml` で以下の設定が可能：

キーは原則小文字 (snake_case)。互換性のため大文字キー (`ANTHROPIC_API_KEY` 等) も小文字にして読み込む。同じファイルに両方あれば小文字を優先。正規化はマージ前にローカル・取得 YAML の両方へ適用する (`config.rs` の `normalize_keys`)。

```yaml
# memento API トークン
d_ytyng_api_token: "あなたのトークン"

# Google Gemini API キー（AI サジェスト・翻訳・TTS機能用）
google_gemini_api_key: "あなたのGemini APIキー"

# Anthropic API キー（Claude を使用する場合）
anthropic_api_key: "あなたのAnthropic APIキー"

# OpenAI API キー（History の要約で fm が使えない時に使用。gpt-6-luna）
openai_api_key: "あなたのOpenAI APIキー"

# LLM プロバイダー選択（デフォルト: anthropic）
# "anthropic": Claude Haiku 4.5 を使用（高速・低コスト）
# "gemini": Google Gemini 2.5 Flash を使用
llm_provider: "anthropic"

# 自動補完機能の有効/無効（デフォルト: true）
auto_completion_enabled: true

# ホワイトスペース（スペース・タブ・改行）の可視化（デフォルト: true）
show_invisibles: true

# 任意。コマンドの stdout (YAML) をこの設定にマージする（コマンド側が優先）
config_override_command: op read "op://development/textpad/config-yaml"
```

**機能**:
- **memento 保存**: memento への保存機能で使用
- **ホワイトスペース可視化**: スペースを `·`、タブを `—`、行末を `¬`、ファイル末尾を `¶` で表示
  - `show_invisibles: false` で非表示にできる
- **AI サジェスト**: LLM を使った文章補完機能
  - 1秒のデバウンス処理で API コール頻度を制御
  - 10文字以上の入力で動作
  - Tab キーでサジェスト採用
  - サジェストは半透明で5秒間表示
  - **auto_completion_enabled: false** でも Option + Enter で手動補完可能
  - ストリーミング表示でリアルタイムに結果を受信
- **翻訳機能**: 日本語⇔英語の自動翻訳
  - 文節ごとに分割して翻訳
  - 元のテキストと翻訳文を並べて表示
  - 日本語含有率で自動的に翻訳方向を判定
- **テキストクリーンアップ**: LLM による文章整形
  - 誤字脱字の修正
  - 表現の改善
  - 構造の最適化
- **読み上げ機能**: 2つの方式を選択可能
  - **ブラウザ音声**: Web Speech API を使用
  - **Gemini TTS**: Gemini 2.5 Flash TTS API を使用（高品質）
  - 言語自動判定で適切な音声を選択
  - 文節ごとに分割して連続再生

**実装場所**:
- 設定読み込み: `src-tauri/src/config.rs` (Rust 側で一元化。`config_override_command` の実行・マージ・キャッシュもここ)
  - フロントには `get_frontend_config` コマンドで機密を含まない項目 (auto_completion_enabled / show_invisibles) だけを渡す。受け口は `src/lib/utils/configUtils.ts`
  - `get_frontend_config` はローカルの config.yaml だけを読み、override コマンドを実行しない (`config::load_local`)。エディタ起動が 1Password の認証待ちで止まり、失敗時にローカル値まで無視されるのを避けるため。これらの値を取得 YAML に書いても効かない
  - memento の API トークンも Rust 側で読む (`create_memento_note`)
  - コマンドはシェル非経由 (shlex)、PATH に Homebrew を補完、60 秒タイムアウト。失敗は 60 秒キャッシュ (自動補完で 1Password のダイアログが連発しないように)
- AI サジェスト: `src/lib/components/AceEditor.svelte`
- History の要約: `src-tauri/src/summary.rs`
  - UUID のファイル名では中身が分からないので、先頭 30KB を 30 文字程度に要約して History に出す
  - 生成元は `fm respond` (macOS 27+ のオンデバイス Foundation Models) → `openai_api_key` (gpt-6-luna) の順。過去のメモも外部へ送ることになるので、クラウド側は要約用に明示的に設定する `openai_api_key` だけにしてある (`anthropic_api_key` があっても送らない)。fm はコンテキストが 4,096 トークンしかないので先頭 2,000 文字だけ渡す
  - fm はシェル非経由で直接起動する。FoundationModels を API で呼ぶには Swift のブリッジが要るため見送った
  - 結果は `~/.config/textpad/history-summaries.json` (ファイル名 → 要約) に保存
  - 生成は非同期。履歴の保存時 (`generate_history_summary`) と、History を開いて未生成のものがあった時 (`get_history_summaries`) にバックグラウンドで始まり、`history-summary-generated` イベントで一覧に反映される。同時生成は 2 件まで、失敗したファイルはアプリ再起動まで再試行しない
- 翻訳・TTS: `src-tauri/src/lib.rs`
- UI コントロール: `src/lib/components/Toolbar.svelte`

### スペルチェック (CYBERNEURA-DEV-1369)

ツールバー右側の **Spell** ボタンで ON / OFF を切り替える (既定 ON)。ON の間、英単語の綴りの誤りに
赤い点線の下線が付き、右クリックで候補への置き換えと「Ignore」(以後その語を誤りとしない) ができる。

- **ACE は本文を自前で描画するので、WebView 標準のスペルチェック (`spellcheck` 属性) は効かない。**
  そのため辞書 (`nspell` + `dictionary-en`、米国英語の Hunspell 辞書) を同梱し、ACE のマーカーで下線を引く。
  辞書は ON の時に初めて dynamic import する (約 550KB)。OS の辞書 (NSSpellChecker) は使っていない
- 語の切り出しと判定は `src/lib/utils/spellcheck.ts` の純関数 (`tests/spellcheck.test.mts`、`pnpm test`)。
  検査しないもの: 日本語等の非ラテン文字、アクセント付きの語、全部大文字・camelCase・数字や `_` 入りの語、
  URL / パス / メールアドレス / `key=value` / `--flag`、`file.ext` のようにピリオドで直結した語、
  インラインコード、Markdown のコードブロック・リンク先、HTML タグ
- 対象は ACE のモードが `markdown` / `text` の時だけ (`SPELLCHECK_MODES`)。ソースコードには下線を出さない
- 検査するのは画面に見えている行 + 上下 20 行だけで、入力・スクロールの 300ms 後に引き直す
  (`AceEditor.svelte` の `runSpellCheck`)。辞書の読み込みは `src/lib/utils/spellChecker.ts`
- ON / OFF と無視する語は localStorage (`textpad.spellCheck.enabled` / `textpad.spellCheck.ignoredWords`)。
  config.yaml には持たない (`src/lib/stores/spellCheckStore.ts`)
- 下線は入力に最大 300ms 遅れるので、候補メニューを出す時と置き換える時に、その位置に今もその語が
  1 語としてあるかを確かめる (`isStillMisspelledWord`)。1 行 5,000 文字を超える行は検査せず、
  30 文字を超える語には候補を出さない (nspell の候補探索が同期で数秒掛かるため)
- textpad は配布していないので、`nspell` (MIT) / `dictionary-en` (MIT AND BSD) のライセンス表示は
  同梱していない。配布することになったら THIRD-PARTY-NOTICES が要る
- `dictionary-en` は package.json の exports が `index.js` (Node の fs で読む) だけなので、
  辞書ファイルは `node_modules/dictionary-en/index.aff?raw` を相対パスで取り込んでいる

### Settings 画面 (CYBERNEURA-DEV-1301)

ツールバーの **Settings** (歯車) か Cmd+, で開くフォーム (`src/lib/components/SettingsModal.svelte`)。
対象は config.yaml の全キー (API キー / トークン 4 つ・`llm_provider`・`auto_completion_enabled`・
`show_invisibles`・`config_override_command`)。フォームの検証と保存パッチは
`src/lib/utils/settingsForm.ts` の純関数 (`tests/settings-form.test.mts`、`pnpm test`)、読み書きは
`src-tauri/src/settings.rs` (Tauri 非依存。単体テストあり)。コマンドは `get_settings` /
`save_settings` / `test_config_override_command` / `open_config_file` / `reveal_config_file`。

- **ローカルのファイルだけを読み書きする。** 保存はロックの中でファイルを読み直し、変えた項目
  だけを差し替える。`config_override_command` が出す値をローカルへ書き戻すと秘密が平文で落ちる
  ため。override が与えるキーはキャッシュ (`Loaded::override_keys`) で判定し、フォームは読み取り
  専用、バックエンドも拒否する。表示の 2 項目 (`auto_completion_enabled` / `show_invisibles`) は
  ローカルからしか読まれないので override の対象外 (`LOCAL_ONLY_FIELDS`)。
- **Settings を開く・保存する時はコマンドを実行も待機もしない** (キャッシュ済みの結果だけを見る)。
  結果が無い間はコマンドとローカル専用の項目以外をロックし (`override_pending`)、「Load」を押した
  時だけ実行して待つ。コマンドが認証待ちで止まっていても開けて、壊れたコマンドを走らせずに直せる。
- **秘密はフロントに返さない** (`secrets_set` に名前だけ)。入力は「1Password から取得 (推奨)」
  (override に書く YAML と `op read` の例をコピー) と「直接入力」。Test は上書きするキーの件数だけ。
- **形式は YAML のまま。** 保存は構造から書き直すのでコメントが消える。コメントのあるファイルは
  一度確認し、初回の上書き前に `config.yaml.bak` (600、書き切ってから rename、既にあれば触らない)
  を残す。逃げ道は「Open config file」と「Show in Finder」。読めないファイルには書かない。
- 一時ファイルは一意な名前を `create_new` で作り、config.yaml が symlink ならリンク先を書く。
- 旧形式の大文字キーは読む時に小文字として扱い、その項目を変えた時は大文字のキーも消す。
- 保存したらキャッシュを無効にし (mtime の比較とは別に明示的に。`CACHE_GENERATION` を進めるだけで
  ロックは取らない — ロックはコマンドの実行中ずっと握られているので、取りに行くとコマンドが
  認証待ちの間は保存が返らない)、window に `textpad-config-changed`
  を出す。AceEditor が受けて自動補完・ホワイトスペース表示を読み直す (再起動不要)。

### Updates

Check for Updates… (Textpad app menu, right below About) is the only check: there is no automatic
one. `src-tauri/src/update.rs` does it all in Rust, so the webview has no updater permission. It reads
`plugins.updater.endpoints` in `tauri.conf.json` (`releases/latest/download/latest.json`), asks
"Install and Restart / Later", downloads with the progress in the menu item's own label (disabled
while it runs; an `AtomicBool` stops clicks queued before that), and verifies against
`plugins.updater.pubkey` with `requireSignedVersion` (a signature whose trusted comment lacks
`version:` or names another version is refused). The check times out after 30 s and the download
after 15 min (the plugin has no timeout of its own). Dialogs are sheets on the main window: without a
parent, rfd shows a `CFUserNotification` alert that is not tied to the window.

- It refuses to install when this copy does not run from `Textpad.app/Contents/MacOS` (under
  `pnpm tauri dev` the plugin would replace `target/debug`).
- It refuses before downloading while voice input runs or an AI request whose answer goes into the
  text (Ask AI, Translate, Clean up; counted by `update::ai_edit()` guards) is in flight.
  Autocomplete and read-aloud do not block it: a restart only drops a suggestion or stops playback.
- After installing (the new `Textpad.app` is in place, this process keeps running), it emits
  `textpad-update-restart-requested`. The window saves through the same path as Quit, then calls
  `finish_update_restart`, which only works once an update was installed. If voice input or an AI
  request started during the download, the window does not restart and shows a snackbar with a
  Restart action; if the save fails, it shows the error and keeps running. Either way the new version
  starts the next time Textpad is opened, and Check for Updates… now offers "Restart / Later" instead
  of downloading it again (the running process still reports the old version). Without a ready window
  it restarts at once (nothing unsaved).
- The restart starts the bundle again with `open -n`, passing the external file being edited
  (canonicalized: a command-line path may be relative to a working directory the new process does
  not share), and exits. `AppHandle::restart()` (the fallback) would replay the launch arguments and reopen the file
  Textpad was started with.

Only release builds make the signed update file: `src-tauri/tauri.release.conf.json` (passed with
`--config` in CI) turns on `bundle.createUpdaterArtifacts`. It stays out of `tauri.conf.json` because
the bundler then requires `TAURI_SIGNING_PRIVATE_KEY`, and local builds would fail. The CI builds with
`--bundles app,dmg` (`dmg` alone makes no `Textpad.app.tar.gz`) and uploads the update file as
`Textpad_<version>_universal.app.tar.gz` with its `.sig`. The publish job downloads them from the
draft, and `scripts/make-latest-json.sh` verifies the signature against `plugins.updater.pubkey` (key
id, Ed25519 over the file, trusted comment, and a `version:` equal to the release) before writing
`latest.json` for `darwin-aarch64` / `darwin-x86_64`; then it is attached and the Release published.
A valid key that does not match the private key is only a warning in the build, so this check is what
stops such a release. The updater key and its password are the repository secrets
`TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (kept in 1Password: losing the key
means installed apps can no longer be updated; replacing `pubkey` after a release breaks updates for
everyone on an older version).

### AI 支援での注意点

1. **Tauri v2 の権限設定**: capabilities/default.json の設定が critical
2. **パス処理**: BaseDirectory API を使って安全にファイル操作
3. **UI スタイル**: Tailwind CSS で統一、custom CSS は避ける
4. **テーマ切り替え**: system の color scheme に合わせて Ace Editor のテーマを切り替え

### トラブルシューティング

**クリップボードが動かん場合**:
- capabilities/default.json に `clipboard-manager:allow-write-text` があるか確認

**ファイル作成できん場合**:
- fs 関連の permissions と path scopes を確認
- BaseDirectory.Home の使用を確認

**UI がおかしい場合**:
- Tailwind classes の使用を確認
- dark mode の対応状況を確認

### アイコン更新手順

固定原画像と配置は `resources/app-icons/`、生成手順は同ディレクトリの README を参照。
`swift scripts/prepare-macos-icons.swift resources/app-icons/layout.json` の後、
`swift scripts/macos-icon.swift build resources/app-icons/AppIcon.iconset src-tauri/icons Textpad`
を実行する。小さい @1x は背景内に約 10%、大きい素材は背景外に四辺各 10% の余白。
sRGB を明示し、PNG 再読込による誤った gAMA を入れない。ICNS の先頭は 1024px、
16/32px は ARGB。`tauri.macos.conf.json` と `src-tauri/Info.plist` で Assets.car を登録する。
通常の `.app` ビルドでも Resources と Info.plist の配置を確認する。Windows/Linux 用 PNG/ICO は変更しない。

### 最新機能

#### 🤖 マルチ LLM プロバイダー対応 (v1.3.0)
- **Claude Haiku 4.5**: デフォルトの LLM プロバイダー
  - モデル: `claude-haiku-4-5-20250924`
  - 高速レスポンス・低コスト
  - ストリーミング対応で即座にフィードバック
  - 全ての AI 機能で使用可能
- **Google Gemini 2.5 Flash**: 従来の LLM プロバイダー
  - TTS 機能は引き続き Gemini を使用
  - config.yaml で切り替え可能
- **実装詳細**:
  - Anthropic Messages API を使用
  - Server-Sent Events (SSE) によるストリーミング
  - content_block_delta イベントからテキスト抽出
  - 日本語含有率による翻訳方向自動判定

#### 🎵 読み上げ機能 (TTS)
- **ブラウザ音声**: 標準の Web Speech API
- **Gemini TTS**: 高品質な AI 音声合成
  - 日本語: Kore 音声、英語: Zephyr 音声
  - 24kHz/16-bit の高音質
  - Rust 側で直接再生（ファイル保存不要）
- **言語自動判定**: 日本語・英語の混在テキストに対応
- **文節分割**: 改行2つで区切って連続再生

#### 🌐 翻訳機能
- **双方向翻訳**: 日本語⇔英語
- **文節保持**: 元の構造を維持
- **並列表示**: 原文と翻訳文を交互に配置

#### 🎤 音声入力機能
- **リアルタイム認識**: macOS の Speech Recognition 使用
- **自動追記**: エディタに直接挿入

#### 🔧 技術的改善
- **セキュリティ強化**: API キーの URL 露出を防止
- **パフォーマンス最適化**: HTTP クライアント共通化
- **エラーハンドリング**: 統一されたエラー処理
- **ストリーミング処理**: futures-util を使った非同期ストリーム処理

### 今後の改善案

- [ ] キーボードショートカットの拡充
- [ ] ファイル検索機能
- [ ] 複数タブ対応
- [ ] 音声読み上げの停止機能
- [ ] より多くの言語への対応

---
