<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { createEventDispatcher } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { editorStore } from '../stores/editorStore';
  import { CONFIG_CHANGED_EVENT, loadConfig, type Config } from '../utils/configUtils';
  import { browser } from '$app/environment';

  export let value: string = '';
  export let readonly: boolean = false;
  export let isLoading: boolean = false; // ローディング状態を公開
  export let filePath: string | null = null; // 開いているファイルのパス (拡張子から ACE mode を決定)

  const dispatch = createEventDispatcher<{
    change: { value: string };
    askLLM: {};
  }>();

  let container: HTMLDivElement;
  let editor: any;
  let isDarkMode = false;
  let ace: any;
  let currentSuggestion = '';
  let suggestStartedTime = null;
  let autoCompletionEnabled = true; // デフォルトは有効
  let currentModeName = ''; // 現在適用している ACE モード名 (初回は必ず適用)
  let modelist: any = null; // ext-modelist のキャッシュ (初回のみ dynamic import)

  // ACE モード名 → dynamic import。Vite が各モードを個別チャンクに分割する。
  // 未登録の拡張子は text モードにフォールバック。
  const MODE_LOADERS: Record<string, () => Promise<unknown>> = {
    markdown: () => import('ace-builds/src-noconflict/mode-markdown'),
    text: () => import('ace-builds/src-noconflict/mode-text'),
    javascript: () => import('ace-builds/src-noconflict/mode-javascript'),
    typescript: () => import('ace-builds/src-noconflict/mode-typescript'),
    jsx: () => import('ace-builds/src-noconflict/mode-jsx'),
    tsx: () => import('ace-builds/src-noconflict/mode-tsx'),
    python: () => import('ace-builds/src-noconflict/mode-python'),
    rust: () => import('ace-builds/src-noconflict/mode-rust'),
    golang: () => import('ace-builds/src-noconflict/mode-golang'),
    ruby: () => import('ace-builds/src-noconflict/mode-ruby'),
    java: () => import('ace-builds/src-noconflict/mode-java'),
    c_cpp: () => import('ace-builds/src-noconflict/mode-c_cpp'),
    csharp: () => import('ace-builds/src-noconflict/mode-csharp'),
    php: () => import('ace-builds/src-noconflict/mode-php'),
    swift: () => import('ace-builds/src-noconflict/mode-swift'),
    kotlin: () => import('ace-builds/src-noconflict/mode-kotlin'),
    scala: () => import('ace-builds/src-noconflict/mode-scala'),
    html: () => import('ace-builds/src-noconflict/mode-html'),
    css: () => import('ace-builds/src-noconflict/mode-css'),
    scss: () => import('ace-builds/src-noconflict/mode-scss'),
    sass: () => import('ace-builds/src-noconflict/mode-sass'),
    less: () => import('ace-builds/src-noconflict/mode-less'),
    json: () => import('ace-builds/src-noconflict/mode-json'),
    yaml: () => import('ace-builds/src-noconflict/mode-yaml'),
    toml: () => import('ace-builds/src-noconflict/mode-toml'),
    xml: () => import('ace-builds/src-noconflict/mode-xml'),
    svg: () => import('ace-builds/src-noconflict/mode-svg'),
    sql: () => import('ace-builds/src-noconflict/mode-sql'),
    sh: () => import('ace-builds/src-noconflict/mode-sh'),
    dockerfile: () => import('ace-builds/src-noconflict/mode-dockerfile'),
    ini: () => import('ace-builds/src-noconflict/mode-ini'),
    lua: () => import('ace-builds/src-noconflict/mode-lua'),
    r: () => import('ace-builds/src-noconflict/mode-r'),
    dart: () => import('ace-builds/src-noconflict/mode-dart'),
    perl: () => import('ace-builds/src-noconflict/mode-perl'),
    diff: () => import('ace-builds/src-noconflict/mode-diff'),
    makefile: () => import('ace-builds/src-noconflict/mode-makefile'),
    elixir: () => import('ace-builds/src-noconflict/mode-elixir'),
    elm: () => import('ace-builds/src-noconflict/mode-elm'),
    clojure: () => import('ace-builds/src-noconflict/mode-clojure'),
    haskell: () => import('ace-builds/src-noconflict/mode-haskell'),
    csv: () => import('ace-builds/src-noconflict/mode-csv'),
    vue: () => import('ace-builds/src-noconflict/mode-vue'),
  };

  async function applyModeForFilePath(path: string | null) {
    if (!editor || !ace) return;

    let modeName: string;
    if (path) {
      // 拡張子検出のためファイル名部分を抽出
      const fileName = path.split(/[\/\\]/).pop() as string;
      try {
        // ext-modelist で拡張子からモードを検出 (初回のみ import、以降はキャッシュを使用)
        if (!modelist) {
          const modelistModule: any = await import('ace-builds/src-noconflict/ext-modelist');
          modelist = modelistModule.default ?? modelistModule;
        }
        const detected = modelist.getModeForPath(fileName);
        const detectedName: string = detected?.name || 'text';
        // MODE_LOADERS に無いモードは text にフォールバック
        modeName = detectedName in MODE_LOADERS ? detectedName : 'text';
      } catch (error) {
        console.warn('Failed to load ext-modelist, falling back to text mode:', error);
        modeName = 'text';
      }
    } else {
      // 外部ファイル無し (スクラッチパッド) は常に markdown
      modeName = 'markdown';
    }

    if (modeName === currentModeName) return;

    try {
      await MODE_LOADERS[modeName]();
      editor.session.setMode(`ace/mode/${modeName}`);
      currentModeName = modeName;
    } catch (error) {
      console.warn(`Failed to load ACE mode '${modeName}':`, error);
      await MODE_LOADERS.text();
      editor.session.setMode('ace/mode/text');
      currentModeName = 'text';
    }
  }

  // ダークモードかどうかを検出
  function checkDarkMode() {
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  // AI サジェストを取得（共通処理）
  async function getSuggestionCore(text: string, isManual: boolean = false) {
    editor.removeGhostText();
    suggestStartedTime = Date.now();
    const currentSuggestStartedTime = suggestStartedTime;

    if (text.trim().length < 10) {
      return;
    }

    try {
      isLoading = true; // ローディング開始
      editor.removeGhostText();
      const suggestion = await invoke<string>('get_text_suggestion', {
        text: text
      });

      if (currentSuggestStartedTime !== suggestStartedTime) {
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
    if (suggestionTimeout) {
      clearTimeout(suggestionTimeout);
    }

    // 既存のサジェストをクリア（デバウンス開始時）
    currentSuggestion = '';

    suggestionTimeout = setTimeout(() => {
      getSuggestion(text);
    }, 1000);
  }

  /// Settings 画面 (CYBERNEURA-DEV-1301) の保存後に呼ばれる
  async function applySavedConfig() {
    try {
      const config = await loadConfig();
      autoCompletionEnabled = config.auto_completion_enabled !== false;
      editor?.setOption('showInvisibles', config.show_invisibles !== false);
    } catch (error) {
      console.error('Failed to reload config:', error);
    }
  }

  onDestroy(() => {
    window.removeEventListener(CONFIG_CHANGED_EVENT, applySavedConfig);
  });

  onMount(async () => {
    if (!browser) return;

    // 動的に ace-builds を読み込み
    const aceModule = await import('ace-builds');
    ace = aceModule.default;

    // ACE のテーマを動的読み込み (mode は filePath に応じて applyModeForFilePath で読み込む)
    await import('ace-builds/src-noconflict/theme-textmate');
    await import('ace-builds/src-noconflict/theme-monokai');
    await import('ace-builds/src-noconflict/ext-language_tools');
    await import('ace-builds/src-noconflict/keybinding-vscode');
    await import('ace-builds/src-noconflict/ext-searchbox');

    // 設定を読み込んで自動補完・ホワイトスペース表示の有効/無効を決める
    let config: Config = {};
    try {
      config = await loadConfig();
    } catch (error) {
      console.error('Failed to load config:', error);
      // エラー時は空の設定 = 全てデフォルト値（有効）で続行する
    }
    // 未設定の場合のデフォルトはどちらも true（有効）
    autoCompletionEnabled = config.auto_completion_enabled !== false;
    const showInvisibles = config.show_invisibles !== false;

    // ACE エディターを初期化
    editor = ace.edit(container);
    
    // DOM レベルで直接キーイベントをキャッチ（VSCode キーバインドより優先）
    const handleDirectKeydown = (event: KeyboardEvent) => {
      console.log('🔍 Direct DOM keydown:', { 
        key: event.key, 
        metaKey: event.metaKey, 
        ctrlKey: event.ctrlKey,
        altKey: event.altKey,
        target: event.target 
      });
      
      if ((event.metaKey || event.ctrlKey) && event.key === 'Enter') {
        console.log('🎯 DIRECT DOM: Cmd+Enter detected - executing askLLM');
        event.preventDefault();
        event.stopPropagation();
        event.stopImmediatePropagation();
        dispatch('askLLM');
        return false;
      }
      
      if (event.altKey && event.key === 'Enter') {
        console.log('🎯 DIRECT DOM: Alt+Enter detected - executing manual suggestion');
        event.preventDefault();
        event.stopPropagation();
        event.stopImmediatePropagation();
        getManualSuggestion();
        return false;
      }
    };
    
    // エディタのコンテナに直接イベントリスナーを追加
    container.addEventListener('keydown', handleDirectKeydown, true); // capture phase で実行

    // ストアにエディターインスタンスを保存
    editorStore.set(editor);

    // ダークモードを検出してテーマを設定
    isDarkMode = checkDarkMode();
    editor.setTheme(isDarkMode ? 'ace/theme/monokai' : 'ace/theme/textmate');
    // 初期モード適用は reactive block ($:) に任せる (editor 作成直後に自動発火する)
    // onMount 内で明示呼び出しすると reactive block と二重実行になるため、ここでは呼ばない
    editor.setOptions({
      enableBasicAutocompletion: true,
      enableSnippets: false,
      enableLiveAutocompletion: true,
      fontSize: 14,
      fontFamily: 'Monaco, Menlo, Ubuntu Mono, monospace',
      showPrintMargin: false,
      showInvisibles,
      wrap: true,
      // scrollPastEnd: false,
      hScrollBarAlwaysVisible: false,
      vScrollBarAlwaysVisible: false,
      readOnly: readonly
    });

    // Settings 画面で保存したら、自動補完・ホワイトスペース表示を読み直して反映する
    window.addEventListener(CONFIG_CHANGED_EVENT, applySavedConfig);

    // VSCode キーバインドを設定
    editor.setKeyboardHandler('ace/keyboard/vscode');
    
    // 検索ボックスモジュールを初期化（Tauri macOS の Cmd+F 問題の回避策）
    ace.config.loadModule("ace/ext/searchbox", function(module) {
      // 検索ボックスを初期化（ただし表示はしない）
      const searchBox = new module.SearchBox(editor);
      editor.searchBox = searchBox;
      
      // 起動時は検索ボックスを非表示にする
      if (editor.searchBox) {
        editor.searchBox.hide();
      }
      
      // Cmd+F / Ctrl+F で検索ボックスを開く
      editor.commands.addCommand({
        name: 'openSearchBox',
        bindKey: { win: 'Ctrl-F', mac: 'Cmd-F' },
        exec: function(editor) {
          if (editor.searchBox) {
            editor.searchBox.show();
          } else {
            // searchBox が初期化されていない場合は、標準の find コマンドを実行
            editor.execCommand('find');
          }
          return true;
        }
      });
      
      // Cmd+H / Ctrl+H で置換ボックスを開く
      editor.commands.addCommand({
        name: 'openReplaceBox',
        bindKey: { win: 'Ctrl-H', mac: 'Cmd-H' },
        exec: function(editor) {
          editor.execCommand('replace');
          return true;
        }
      });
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

    
    // デバッグ: ACE コマンドの確認
    console.log('🔧 ACE Commands count:', Object.keys(editor.commands.commands).length);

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
      // DOM イベントリスナーを削除
      container.removeEventListener('keydown', handleDirectKeydown, true);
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

  // editor 作成時および filePath 変更時に mode を適用
  // (dynamic import による非同期処理。完了まではハイライト無しで表示される)
  $: if (editor) {
    applyModeForFilePath(filePath);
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

  /* テーマ既定の invisible 色は薄すぎて視認しづらいので濃くする */
  .ace-editor-container:global(.ace-tm) :global(.ace_invisible) {
    color: #b0b0b0;
  }
  .ace-editor-container:global(.ace-monokai) :global(.ace_invisible) {
    color: #6a6a62;
  }
</style>
