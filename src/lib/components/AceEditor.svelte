<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { createEventDispatcher } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { editorStore } from '../stores/editorStore';
  import { CONFIG_CHANGED_EVENT, loadConfig, type Config } from '../utils/configUtils';
  import { browser } from '$app/environment';
  import { ignoreWord, ignoredWords, spellCheckEnabled } from '../stores/spellCheckStore';
  import { loadSpellChecker, type SpellChecker } from '../utils/spellChecker';
  import {
    SPELLCHECK_MODES,
    fencedCodeRows,
    findMisspellings,
    isStillMisspelledWord,
    misspellingAt,
    normalizeWord,
    type Misspelling
  } from '../utils/spellcheck';

  export let value: string = '';
  export let readonly: boolean = false;
  export let isLoading: boolean = false; // ローディング状態を公開
  export let filePath: string | null = null; // 開いているファイルのパス (拡張子から ACE mode を決定)
  export let documentVersion = 0;

  const dispatch = createEventDispatcher<{
    change: { value: string };
    askLLM: null;
  }>();

  let container: HTMLDivElement;
  // onMount は async なので、エディタの後始末は onDestroy から呼ぶ
  let cleanupEditor: (() => void) | null = null;
  let editor: any;
  let appliedDocumentVersion = -1;
  let replacingValue = false;
  let isDarkMode = false;
  let ace: any;
  let currentSuggestion = '';
  let suggestStartedTime = null;
  let autoCompletionEnabled = true; // デフォルトは有効
  let currentModeName = ''; // 現在適用している ACE モード名 (初回は必ず適用)
  let modelist: any = null; // ext-modelist のキャッシュ (初回のみ dynamic import)

  // --- スペルチェック (CYBERNEURA-DEV-1369) ---
  // 画面に見えている行の英単語を辞書で引き、誤りに ACE のマーカー (下線) を付ける。
  // 語の切り出しと判定は utils/spellcheck.ts、辞書は utils/spellChecker.ts。
  const SPELLCHECK_DELAY_MS = 300;
  /// 画面の上下に余分に検査しておく行数 (少しスクロールしても下線が先に出ているように)
  const SPELLCHECK_ROW_MARGIN = 20;
  const SPELL_SUGGESTION_LIMIT = 6;
  let spellChecker: SpellChecker | null = null;
  let spellMarkerIds: number[] = [];
  let misspellings: Misspelling[] = [];
  let spellCheckTimeout: number | null = null;
  /// 辞書の読み込み待ちの間に OFF や再実行が入ったら、古い方の結果を捨てるための世代
  let spellCheckGeneration = 0;
  /// 誤りの語を右クリックした時の候補メニュー
  let spellMenu: { x: number; y: number; target: Misspelling; suggestions: string[] } | null = null;
  let spellMenuElement: HTMLDivElement | null = null;
  /// 各行が Markdown のコードブロックの中か。先頭から数える必要があるので、
  /// 本文かモードが変わった時にだけ作り直す (スクロールのたびに全行を読まない)
  let fencedRowsCache: boolean[] | null = null;

  function isSpellCheckActive(): boolean {
    return $spellCheckEnabled && SPELLCHECK_MODES.has(currentModeName);
  }

  /// 予約済み・辞書の読み込み待ちの検査を取り消し、下線と候補メニューを今すぐ消す
  function stopSpellCheck() {
    if (spellCheckTimeout) {
      clearTimeout(spellCheckTimeout);
      spellCheckTimeout = null;
    }
    spellCheckGeneration++;
    closeSpellMenu();
    clearSpellMarkers();
  }

  function clearSpellMarkers() {
    if (editor) {
      for (const id of spellMarkerIds) {
        editor.session.removeMarker(id);
      }
    }
    spellMarkerIds = [];
    misspellings = [];
  }

  function scheduleSpellCheck() {
    // OFF や対象外のモードでは待たずに消す。待つと、入力やスクロールが続く間ずっと下線が残る
    if (!isSpellCheckActive()) {
      stopSpellCheck();
      return;
    }
    if (spellCheckTimeout) {
      clearTimeout(spellCheckTimeout);
    }
    spellCheckTimeout = setTimeout(runSpellCheck, SPELLCHECK_DELAY_MS);
  }

  async function runSpellCheck() {
    spellCheckTimeout = null;
    if (!editor || !ace) return;
    if (!isSpellCheckActive()) {
      stopSpellCheck();
      return;
    }
    const generation = ++spellCheckGeneration;
    if (!spellChecker) {
      try {
        spellChecker = await loadSpellChecker();
      } catch (error) {
        console.error('Failed to load the spelling dictionary:', error);
        return;
      }
      // 読み込みを待つ間に OFF・再実行・破棄があれば、そちらに任せる
      if (generation !== spellCheckGeneration || !editor) return;
    }
    const checker = spellChecker;
    const session = editor.session;
    if (currentModeName === 'markdown' && !fencedRowsCache) {
      fencedRowsCache = fencedCodeRows(session.getDocument().getAllLines());
    }
    const found = findMisspellings(
      (row) => session.getLine(row),
      session.getLength(),
      (word) => checker.correct(word),
      {
        firstRow: editor.renderer.getFirstVisibleRow() - SPELLCHECK_ROW_MARGIN,
        lastRow: editor.renderer.getLastVisibleRow() + SPELLCHECK_ROW_MARGIN,
        fenced: currentModeName === 'markdown' ? fencedRowsCache : null,
        ignored: $ignoredWords
      }
    );
    clearSpellMarkers();
    const Range = ace.require('ace/range').Range;
    misspellings = found;
    spellMarkerIds = found.map((m) =>
      editor.session.addMarker(new Range(m.row, m.start, m.row, m.end), 'textpad-spell-error', 'text', false)
    );
  }

  function closeSpellMenu() {
    spellMenu = null;
  }

  // 誤りの語の上で右クリックした時だけ、候補メニューを出す。それ以外は標準のメニューに任せる
  async function handleSpellContextMenu(event: MouseEvent) {
    closeSpellMenu();
    if (!editor || !spellChecker || misspellings.length === 0) return;
    const pos = editor.renderer.screenToTextCoordinates(event.clientX, event.clientY);
    const target = misspellingAt(misspellings, pos.row, pos.column);
    if (!target) return;
    // 下線は最大 SPELLCHECK_DELAY_MS 遅れて追従するので、その位置に今もその語があるかを確かめる
    if (!isStillMisspelledWord(editor.session.getLine(target.row), target)) return;
    event.preventDefault();
    event.stopPropagation();
    const menu = {
      x: event.clientX,
      y: event.clientY,
      target,
      // 読み取り専用のエディタでは置き換えられないので、候補は出さない (無視だけできる)
      suggestions: editor.getReadOnly()
        ? []
        : spellChecker.suggest(normalizeWord(target.word)).slice(0, SPELL_SUGGESTION_LIMIT)
    };
    spellMenu = menu;
    // 画面の右端・下端で押した時にはみ出さないよう、描画された大きさを測って内側へ寄せる
    await tick();
    if (spellMenu !== menu || !spellMenuElement) return;
    const rect = spellMenuElement.getBoundingClientRect();
    const x = Math.max(0, Math.min(menu.x, window.innerWidth - rect.width));
    const y = Math.max(0, Math.min(menu.y, window.innerHeight - rect.height));
    if (x !== menu.x || y !== menu.y) {
      spellMenu = { ...menu, x, y };
    }
  }

  function applySpellSuggestion(suggestion: string) {
    if (!spellMenu || !editor || !ace) return;
    const { target } = spellMenu;
    closeSpellMenu();
    // session.replace は readOnly を見ないので、ここで確かめる
    if (editor.getReadOnly()) return;
    // メニューを出している間に本文が変わっていたら、別の文字を書き換えてしまうので何もしない
    if (!isStillMisspelledWord(editor.session.getLine(target.row), target)) return;
    const Range = ace.require('ace/range').Range;
    editor.session.replace(new Range(target.row, target.start, target.row, target.end), suggestion);
    editor.focus();
  }

  function ignoreSpellMenuWord() {
    if (!spellMenu) return;
    const word = normalizeWord(spellMenu.target.word);
    closeSpellMenu();
    // ignoredWords の変更を下の reactive block が拾って、下線を引き直す
    ignoreWord(word);
    editor?.focus();
  }

  function handleSpellMenuKeydown(event: KeyboardEvent) {
    if (spellMenu && event.key === 'Escape') {
      event.stopPropagation();
      closeSpellMenu();
      editor?.focus();
    }
  }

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

    if (filePath !== path || modeName === currentModeName) return;

    try {
      await MODE_LOADERS[modeName]();
      if (filePath !== path) return;
      editor.session.setMode(`ace/mode/${modeName}`);
      currentModeName = modeName;
      // スペルチェックの対象かどうかはモードで決まる
      fencedRowsCache = null;
      scheduleSpellCheck();
    } catch (error) {
      console.warn(`Failed to load ACE mode '${modeName}':`, error);
      await MODE_LOADERS.text();
      if (filePath !== path) return;
      editor.session.setMode('ace/mode/text');
      currentModeName = 'text';
      fencedRowsCache = null;
      scheduleSpellCheck();
    }
  }

  // ダークモードかどうかを検出
  function checkDarkMode() {
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  // AI サジェストを取得（共通処理）
  async function getSuggestionCore(text: string, isManual: boolean = false) {
    if (readonly) return;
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
    // onMount は async なので、そこで返した後始末の関数は Svelte に呼ばれない。
    // スペルチェックが足したリスナーとタイマーはここで外す。
    // 辞書の読み込み待ちが残っていても、世代を進めて破棄後のエディタに触らせない
    container?.removeEventListener('contextmenu', handleSpellContextMenu, true);
    window.removeEventListener('resize', scheduleSpellCheck);
    stopSpellCheck();
    cleanupEditor?.();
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
    // ACE 自身の contextmenu 処理より先に見るため capture phase で受ける
    container.addEventListener('contextmenu', handleSpellContextMenu, true);
    window.addEventListener('resize', scheduleSpellCheck);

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
    ace.config.loadModule("ace/ext/searchbox", function(module: any) {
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
        exec: function(editor: any) {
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
        exec: function(editor: any) {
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

    // 内容が変更されたときのイベントリスナー
    editor.on('change', (delta: any) => {
      // 本文が動くと下線の位置がずれるので、引き直す。候補メニューの対象も古くなる
      fencedRowsCache = null;
      closeSpellMenu();
      scheduleSpellCheck();
      const newValue = editor.getValue();
      if (!replacingValue && newValue !== value) {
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
      // 検査するのは見えている行だけなので、新しく見えた行を検査する
      closeSpellMenu();
      scheduleSpellCheck();
    });

    // Tab キーでサジェストを採用
    editor.commands.addCommand({
      name: 'acceptSuggestion',
      bindKey: { win: 'Tab', mac: 'Tab' },
      exec: function(editor: any) {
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

    cleanupEditor = () => {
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

  function syncValue(nextValue: string, version: number) {
    const switchedFile = version !== appliedDocumentVersion;
    if (!switchedFile && nextValue === editor.getValue()) return;

    replacingValue = true;
    try {
      if (switchedFile) {
        appliedDocumentVersion = version;
        if (suggestionTimeout !== null) clearTimeout(suggestionTimeout);
        suggestStartedTime = null;
        clearSuggestion();
        editor.session.setValue(nextValue);
        editor.session.setScrollTop(0);
      } else {
        const cursorPosition = editor.getCursorPosition();
        editor.setValue(nextValue, -1);
        editor.moveCursorToPosition(cursorPosition);
      }
    } finally {
      replacingValue = false;
    }
  }

  $: if (editor) syncValue(value, documentVersion);
  $: if (editor) {
    editor.setReadOnly(readonly);
    if (readonly) {
      editor.completer?.detach();
      editor.searchBox?.hide();
      closeSpellMenu();
    }
  }

  // editor 作成時および filePath 変更時に mode を適用
  // (dynamic import による非同期処理。完了まではハイライト無しで表示される)
  $: if (editor) {
    applyModeForFilePath(filePath);
  }

  // スペルチェックの ON / OFF (ツールバー) と無視する語が変わったら、下線を引き直す
  // (OFF にした時は scheduleSpellCheck が待たずに消す)
  $: if (editor) {
    $spellCheckEnabled;
    $ignoredWords;
    closeSpellMenu();
    scheduleSpellCheck();
  }

  // 外部からエディターにフォーカスできるメソッドを公開
  export function focus() {
    if (editor) {
      editor.focus();
    }
  }

</script>

<svelte:window on:keydown|capture={handleSpellMenuKeydown} />

<div
  bind:this={container}
  class="ace-editor-container"
></div>

{#if spellMenu}
  <!-- メニューの外を押したら閉じるための、画面全体を覆う透明な層 -->
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
  <div class="spell-menu-backdrop" on:click={closeSpellMenu} on:contextmenu|preventDefault={closeSpellMenu}></div>
  <div bind:this={spellMenuElement} class="spell-menu" role="menu" style="left: {spellMenu.x}px; top: {spellMenu.y}px;">
    {#each spellMenu.suggestions as suggestion}
      <button type="button" role="menuitem" class="spell-menu-item" on:click={() => applySpellSuggestion(suggestion)}>
        {suggestion}
      </button>
    {:else}
      <div class="spell-menu-empty">No suggestions</div>
    {/each}
    <div class="spell-menu-separator"></div>
    <button type="button" role="menuitem" class="spell-menu-item" on:click={ignoreSpellMenuWord}>
      Ignore "{spellMenu.target.word}"
    </button>
  </div>
{/if}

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

  /* 綴りの誤りの下線。ACE が位置と大きさを inline style で与えるマーカー */
  .ace-editor-container :global(.textpad-spell-error) {
    position: absolute;
    box-sizing: border-box;
    border-bottom: 2px dotted #e5484d;
  }

  .spell-menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
  }

  .spell-menu {
    position: fixed;
    z-index: 61;
    min-width: 10rem;
    max-width: 20rem;
    padding: 0.25rem 0;
    font-size: 0.875rem;
    color: #262626;
    background: #ffffff;
    border: 1px solid #d4d4d4;
    border-radius: 0.375rem;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.2);
  }

  .spell-menu-item {
    display: block;
    width: 100%;
    padding: 0.25rem 0.75rem;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .spell-menu-item:hover,
  .spell-menu-item:focus-visible {
    background: #e5e5e5;
  }

  .spell-menu-empty {
    padding: 0.25rem 0.75rem;
    color: #737373;
  }

  .spell-menu-separator {
    margin: 0.25rem 0;
    border-top: 1px solid #e5e5e5;
  }

  @media (prefers-color-scheme: dark) {
    .spell-menu {
      color: #e5e5e5;
      background: #262626;
      border-color: #525252;
    }

    .spell-menu-item:hover,
    .spell-menu-item:focus-visible {
      background: #404040;
    }

    .spell-menu-empty {
      color: #a3a3a3;
    }

    .spell-menu-separator {
      border-top-color: #404040;
    }
  }
</style>
