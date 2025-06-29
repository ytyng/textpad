<script lang="ts">
  import { onMount } from 'svelte';
  import { createEventDispatcher } from 'svelte';
  import ace from 'ace-builds';
  import { invoke } from '@tauri-apps/api/core';
  import { editorStore } from '../stores/editorStore';
  import { loadConfig } from '../utils/configUtils';

  // ACE のワーカーとテーマを設定
  import 'ace-builds/src-noconflict/mode-markdown';
  import 'ace-builds/src-noconflict/theme-textmate';
  import 'ace-builds/src-noconflict/theme-monokai';
  import 'ace-builds/src-noconflict/ext-language_tools';

  export let value: string = '';
  export let readonly: boolean = false;
  export let isLoading: boolean = false; // ローディング状態を公開

  const dispatch = createEventDispatcher<{
    change: { value: string };
  }>();

  let container: HTMLDivElement;
  let editor: ace.Ace.Editor;
  let isDarkMode = false;
  let currentSuggestion = '';
  let suggestStartedTime = null;
  let autoCompletionEnabled = true; // デフォルトは有効

  // ダークモードかどうかを検出
  function checkDarkMode() {
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  // AI サジェストを取得（共通処理）
  async function getSuggestionCore(text: string, isManual: boolean = false) {
    editor.removeGhostText();
    suggestStartedTime = Date.now();
    const currentSuggestStartedTime = suggestStartedTime;

    console.log('getSuggestionCore called with text length:', text.trim().length, 'manual:', isManual);

    if (text.trim().length < 10) {
      console.log('Skipping suggestion - text length insufficient');
      return;
    }

    console.log('Requesting suggestion for text:', text.substring(text.length - 50));

    try {
      isLoading = true; // ローディング開始
      editor.removeGhostText();
      const suggestion = await invoke<string>('get_text_suggestion', {
        text: text
      });

      console.log('Received suggestion:', suggestion);

      if (currentSuggestStartedTime !== suggestStartedTime) {
        console.log('Suggestion request was cancelled due to new input');
        return; // 新しい入力があった場合はサジェストを無視
      }

      if (suggestion && suggestion.length > 0) {
        currentSuggestion = suggestion;
        editor.setGhostText(suggestion, editor.getCursorPosition());
      }
    } catch (error) {
      console.error('Failed to get suggestion:', error);
    } finally {
      isLoading = false; // ローディング終了
    }
  }

  // 自動補完用のサジェスト取得
  async function getSuggestion(text: string) {
    // 自動補完が無効になっている場合はスキップ
    if (!autoCompletionEnabled) {
      console.log('Skipping suggestion - auto completion disabled');
      return;
    }

    await getSuggestionCore(text, false);
  }

  // 手動補完用のサジェスト取得
  async function getManualSuggestion() {
    const text = editor.getValue();
    await getSuggestionCore(text, true);
  }

  function hideSuggestion() {
    if (editor) {
      editor.removeGhostText();
    }
  }

  // サジェストを完全にクリア（採用時や取り消し時に使用）
  function clearSuggestion() {
    editor.removeGhostText();
    currentSuggestion = '';
  }

  // サジェストを採用
  function acceptSuggestion() {
    console.log('acceptSuggestion called with currentSuggestion:', currentSuggestion);
    if (!editor || !currentSuggestion) return;

    const cursor = editor.getCursorPosition();
    editor.session.insert(cursor, currentSuggestion);
    clearSuggestion();
    editor.focus();

    // 新しいテキストで再度サジェストを取得
    setTimeout(() => {
      const newValue = editor.getValue();
      debouncedGetSuggestion(newValue);
    }, 100);
  }

  // デバウンス処理
  let suggestionTimeout: number | null = null;
  function debouncedGetSuggestion(text: string) {
    console.log('debouncedGetSuggestion called');
    if (suggestionTimeout) {
      clearTimeout(suggestionTimeout);
    }

    // 既存のサジェストをクリア（デバウンス開始時）
    currentSuggestion = '';

    suggestionTimeout = setTimeout(() => {
      console.log('Debounce timeout - calling getSuggestion');
      getSuggestion(text);
    }, 1000);
  }

  onMount(() => {
    // 設定を読み込んで自動補完の有効/無効を設定
    loadConfig().then((config) => {
      // AUTO_COMPLETION_ENABLED が設定されてなかったら、デフォルトは true（有効）
      autoCompletionEnabled = config.AUTO_COMPLETION_ENABLED !== false;
      console.log('Auto completion enabled:', autoCompletionEnabled);
    }).catch((error) => {
      console.error('Failed to load config for auto completion:', error);
      // エラー時はデフォルト値（有効）を維持
      autoCompletionEnabled = true;
    });

    // ACE エディターを初期化
    editor = ace.edit(container);

    // ストアにエディターインスタンスを保存
    editorStore.set(editor);

    // ダークモードを検出してテーマを設定
    isDarkMode = checkDarkMode();
    editor.setTheme(isDarkMode ? 'ace/theme/monokai' : 'ace/theme/textmate');
    editor.session.setMode('ace/mode/markdown');
    editor.setOptions({
      enableBasicAutocompletion: true,
      enableSnippets: false,
      enableLiveAutocompletion: true,
      fontSize: 14,
      fontFamily: 'Monaco, Menlo, Ubuntu Mono, monospace',
      showPrintMargin: false,
      wrap: true,
      // scrollPastEnd: false,
      hScrollBarAlwaysVisible: false,
      vScrollBarAlwaysVisible: false,
      readOnly: readonly
    });

    // 横スクロールを完全に無効化
    editor.renderer.setHScrollBarAlwaysVisible(false);
    editor.renderer.setScrollMargin(0, 0, 0, 0);

    // エディターの内部 padding を設定
    editor.renderer.setScrollMargin(4, 4, 4, 4);
    editor.renderer.setPadding(4);

    // 初期値を設定
    editor.setValue(value, -1);

    // 内容が変更されたときのイベントリスナー
    editor.on('change', (delta) => {
      const newValue = editor.getValue();
      if (newValue !== value) {
        value = newValue;
        dispatch('change', { value: newValue });

        // ユーザー入力の場合は即座にサジェストを消去
        if (delta.action === 'insert' || delta.action === 'remove') {
          hideSuggestion(); // 表示だけ即座に消す
        }

        // AI サジェストをデバウンスで取得（clearSuggestion は debouncedGetSuggestion 内で行う）
        debouncedGetSuggestion(newValue);
      }
    });

    // カーソル移動時にサジェストを消去
    editor.on('changeSelection', () => {
      clearSuggestion();
    });

    // スクロール時にもサジェストを消去
    editor.session.on('changeScrollTop', () => {
      hideSuggestion(); // スクロール時は表示だけ隠す
    });

    // Tab キーでサジェストを採用
    editor.commands.addCommand({
      name: 'acceptSuggestion',
      bindKey: { win: 'Tab', mac: 'Tab' },
      exec: function(editor) {
        if (currentSuggestion) {
          acceptSuggestion();
          return true;
        }
        return false; // デフォルトの Tab 動作を実行
      }
    });

    // Option + Enter で手動サジェストを取得
    editor.commands.addCommand({
      name: 'getManualSuggestion',
      bindKey: { win: 'Alt-Enter', mac: 'Alt-Enter' },
      exec: function(editor) {
        getManualSuggestion();
        return true;
      }
    });

    // ダークモード切り替えを監視
    const darkModeMediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    const handleDarkModeChange = (e: MediaQueryListEvent) => {
      isDarkMode = e.matches;
      editor.setTheme(isDarkMode ? 'ace/theme/monokai' : 'ace/theme/textmate');
    };
    darkModeMediaQuery.addEventListener('change', handleDarkModeChange);

    // クリーンアップ
    return () => {
      darkModeMediaQuery.removeEventListener('change', handleDarkModeChange);
      clearSuggestion();
      if (editor) {
        editor.destroy();
      }
      // ストアもクリア
      editorStore.set(null);
    };
  });

  // 外部から値が変更されたときの処理
  $: if (editor && value !== editor.getValue()) {
    const cursorPosition = editor.getCursorPosition();
    editor.setValue(value, -1);
    editor.moveCursorToPosition(cursorPosition);
  }

  // 外部からエディターにフォーカスできるメソッドを公開
  export function focus() {
    if (editor) {
      editor.focus();
    }
  }

</script>

<div
  bind:this={container}
  class="ace-editor-container"
></div>

<style>
  .ace-editor-container {
    width: 100%;
    height: 100%;
    min-height: 400px;
  }
</style>
