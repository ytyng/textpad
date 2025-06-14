# TextPad 開発ノート

## プロジェクト概要

TextPad は Tauri + SvelteKit で構築されたシンプルなテキストエディタアプリやで。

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
# macOS アプリ: src-tauri/target/release/bundle/macos/textpad.app
# DMG: src-tauri/target/release/bundle/dmg/textpad_*.dmg
```

### ファイル保存場所

- 保存先: `$HOME/.textpad/`
- ファイル名: UUID7 ベース（例: `01976e7a-xxxx.md`）
- 現在編集中: `current.md`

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

### 今後の改善案

- [ ] キーボードショートカットの拡充
- [ ] ファイル検索機能
- [ ] 複数タブ対応
- [ ] 設定画面の追加

---

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>