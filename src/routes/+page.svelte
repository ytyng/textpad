<script lang="ts">
  import { onMount } from 'svelte';
  import { writeText } from '@tauri-apps/plugin-clipboard-manager';
  import { open } from '@tauri-apps/plugin-shell';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import AceEditor from '$lib/components/AceEditor.svelte';
  import Toolbar from '$lib/components/Toolbar.svelte';
  import Snackbar from '$lib/components/Snackbar.svelte';
  import FileList from '$lib/components/FileList.svelte';
  import HelpDialog from '$lib/components/HelpDialog.svelte';
  import SettingsModal from '$lib/components/SettingsModal.svelte';
  import {
    editorContentStore,
    snackbarStore,
    showSnackbar,
    hideSnackbar
  } from '$lib/stores/appStore';
  import { 
    loadCurrentFile, 
    saveCurrentFile, 
    createNewFile,
    getTextpadDir 
  } from '$lib/utils/fileUtils';
  import { createMementoNote } from '$lib/utils/mementoUtils';
  import { formatCode } from '$lib/code-formatter';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  
  let aceEditor: AceEditor;
  let content = $state('');
  let showFileList = $state(false);
  let showHelpDialog = $state(false);
  /// Settings 画面 (ツールバーの Settings、Cmd+,)
  let showSettings = $state(false);
  let saveTimeoutId: number | null = null;
  let audioCacheClearTimeoutId: number | null = null;
  let originalContent = $state(''); // ファイルから読み込んだ元の内容
  let isDirty = $state(false); // 内容が変更されたかどうか
  let isListening = $state(false);
  let interimTranscript = $state('');
  let isLoadingLLM = $state(false); // LLM 通信中フラグ
  let isLoadingAutoComplete = $state(false); // 自動補完通信中フラグ
  let isLoadingTranslate = $state(false); // 翻訳通信中フラグ
  let isLoadingClean = $state(false); // クリーン通信中フラグ
  let isLoadingReadAloud = $state(false); // 読み上げ通信中フラグ
  let isReadingAloud = $state(false); // 読み上げ実行中フラグ
  let externalFilePath = $state<string | null>(null); // 外部ファイルパス
  
  // ストアの状態を取得
  const snackbarState = $derived($snackbarStore);
  
  // 統合された通信インジケーター状態
  const isLoading = $derived(isLoadingLLM || isLoadingAutoComplete || isLoadingTranslate || isLoadingClean || isLoadingReadAloud);
  
  // 初期化
  onMount(() => {
    loadCurrentFile().then((loadedContent) => {
      content = loadedContent;
      originalContent = content; // 元の内容を保存
      isDirty = false;
      editorContentStore.set(content);

      // エディターの初期化を待ってからフォーカス
      setTimeout(() => {
        if (aceEditor) {
          aceEditor.focus();
        }
      }, 100);
    }).catch((error) => {
      showSnackbar('Failed to load file');
    });

    // 音声認識結果のイベントリスナー
    listen('speech-recognition-result', (event) => {
      const result = event.payload as { text: string; is_final: boolean };

      if (result.is_final) {
        // 最終結果をエディタに追加
        const newContent = content + result.text;
        content = newContent;
        editorContentStore.set(newContent);
        isDirty = true;

        // 自動保存をトリガー
        handleContentChange({ detail: { value: newContent } } as CustomEvent);

        // 音声認識を停止
        isListening = false;
        interimTranscript = '';
      } else {
        // 途中結果を表示
        interimTranscript = result.text;
      }
    });

    listen('speech-recognition-started', () => {
      // 音声認識開始時の処理（必要に応じて）
    });

    listen('speech-recognition-stopped', () => {
      isListening = false;
      interimTranscript = '';
    });

    listen('speech-recognition-error', (event) => {
      isListening = false;
      interimTranscript = '';
      showSnackbar('Voice recognition error occurred');
    });

    // 外部ファイルを開く共通処理
    async function openExternalFile(filePath: string) {
      try {
        if (isDirty) {
          if (externalFilePath) {
            await invoke('save_external_file', { path: externalFilePath, content });
          } else if (content.trim()) {
            await saveCurrentFile(content);
          }
        }

        const fileContent = await invoke<string>('read_external_file', { path: filePath });
        content = fileContent;
        originalContent = fileContent;
        isDirty = false;
        externalFilePath = filePath;

        editorContentStore.set(fileContent);

        const fileName = filePath.split('/').pop() || filePath;
        await getCurrentWindow().setTitle(`Textpad - ${fileName}`);

        showSnackbar(`Opened ${fileName}`);
      } catch (error) {
        const errorMessage = error instanceof Error ? error.message : String(error);
        showSnackbar(`Failed to open file: ${errorMessage}`);
      }
    }

    // 外部ファイルオープンイベントのリスナー登録後に pending file を取得する
    // （listen は非同期なので、登録完了を待ってから FRONTEND_READY を true にする必要がある）
    (async () => {
      await listen<string>('open-external-file', async (event) => {
        await openExternalFile(event.payload);
      });

      // 起動時に pending の外部ファイルがあれば開く（Finder "Open with" / CLI 引数）
      const pendingFile = await invoke<string | null>('take_pending_external_file');
      if (pendingFile) {
        await openExternalFile(pendingFile);
      }
    })();

    // キーボードショートカットの設定
    const handleKeydown = (event: KeyboardEvent) => {
      // Settings 画面が開いている間は、裏のエディタへのショートカットを止める
      if (showSettings) return;
      if (event.metaKey || event.ctrlKey) {
        if (event.key === ',') {
          event.preventDefault();
          showSettings = true;
        } else if (event.key === 'n') {
          event.preventDefault();
          handleNewFile();
        } else if (event.key === 's') {
          event.preventDefault();
          handleSaveFile();
        } else if (event.key === 'c' && event.shiftKey) {
          event.preventDefault();
          handleCopyToClipboard();
        }
      }
    };
    
    document.addEventListener('keydown', handleKeydown);
    
    return () => {
      document.removeEventListener('keydown', handleKeydown);
      if (saveTimeoutId) {
        clearTimeout(saveTimeoutId);
      }
    };
  });
  
  // 内容が変更されたときの自動保存
  function handleContentChange(event: CustomEvent<{ value: string }>) {
    content = event.detail.value;
    editorContentStore.set(content);
    
    // 変更状態を追跡
    isDirty = content !== originalContent;
    
    // デバウンス処理でオーディオキャッシュをクリア（5秒後）
    if (audioCacheClearTimeoutId) {
      clearTimeout(audioCacheClearTimeoutId);
    }
    
    audioCacheClearTimeoutId = setTimeout(() => {
      invoke('clear_audio_cache').catch((error) => {
        console.log('Failed to clear audio cache:', error);
      });
    }, 5000); // 5秒後にクリア
    
    // デバウンス処理で自動保存
    if (saveTimeoutId) {
      clearTimeout(saveTimeoutId);
    }
    
    // 外部ファイル編集中は auto-save しない（閉じる時・New時・別ファイルを開く時に保存）
    if (externalFilePath) return;

    saveTimeoutId = setTimeout(async () => {
      if (!isDirty) return;
      try {
        await saveCurrentFile(content);
      } catch (error) {
        console.error('Auto-save failed:', error);
      }
    }, 1000); // 1秒後に保存
  }
  
  // 新規ファイル作成
  async function handleNewFile() {
    try {
      if (externalFilePath) {
        // 外部ファイルモード: dirty なら外部ファイルに保存するだけ（履歴コピーは作らない）
        if (isDirty) {
          await invoke('save_external_file', { path: externalFilePath, content });
        }
        externalFilePath = null;
        await getCurrentWindow().setTitle('Textpad ( ⇧⌘\' )');
      } else {
        // スクラッチパッドモード: dirty なら履歴に保存
        if (content.trim() && isDirty) {
          const fileName = await createNewFile(content);
          // History に出す要約を作らせる。LLM を待たないよう await しない
          invoke('generate_history_summary', { fileName }).catch((error) =>
            console.error('Failed to start history summary:', error)
          );
          const shortFileName = fileName.substring(0, 8) + '...';
          showSnackbar(
            `Saved editing file to ~/.config/textpad/histories/${shortFileName}.md`,
            'Open',
            async () => {
              const textpadDir = await getTextpadDir();
              const filePath = `${textpadDir}/histories/${fileName}`;
              await open(filePath);
            }
          );
        }
      }

      // 新しい空の内容に設定
      content = '';
      originalContent = '';
      isDirty = false;
      editorContentStore.set('');
      await saveCurrentFile('');

      // エディターにフォーカス
      if (aceEditor) {
        aceEditor.focus();
      }
    } catch (error) {
      showSnackbar('Failed to create file');
      console.error(error);
    }
  }
  
  // 外部ファイルを閉じてスクラッチパッドに戻る
  async function handleCloseExternalFile() {
    // dirty なら外部ファイルに保存
    if (isDirty && externalFilePath) {
      try {
        await invoke('save_external_file', { path: externalFilePath, content });
      } catch (error) {
        console.error('Failed to save external file before closing:', error);
      }
    }

    externalFilePath = null;
    await getCurrentWindow().setTitle('Textpad ( ⇧⌘\' )');

    // スクラッチパッドの内容を復元
    const loadedContent = await loadCurrentFile();
    content = loadedContent;
    originalContent = loadedContent;
    isDirty = false;
    editorContentStore.set(loadedContent);

    if (aceEditor) {
      aceEditor.focus();
    }
  }

  // 手動保存（Cmd+S）
  async function handleSaveFile() {
    if (!isDirty) return;
    try {
      if (externalFilePath) {
        await invoke('save_external_file', { path: externalFilePath, content });
      } else {
        await saveCurrentFile(content);
      }
      originalContent = content;
      isDirty = false;
      showSnackbar('Saved');
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Save failed: ${errorMessage}`);
    }
  }

  // ファイル一覧を開く
  function handleOpenFileList() {
    showFileList = true;
  }
  
  // クリップボードにコピー
  async function handleCopyToClipboard() {
    try {
      await writeText(content);
      showSnackbar('Copied to clipboard');
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Failed to copy to clipboard: ${errorMessage}`);
    }
  }
  
  // memento を標準ブラウザで開く
  async function handleOpenMemento(noteId: number) {
    try {
      const mementoUrl = `https://memento.ytyng.com/?n=${noteId}&g=47`;
      await open(mementoUrl);
    } catch (error) {
      showSnackbar('Failed to open memento in browser');
    }
  }
  
  // memento に保存
  async function handleSaveToMemento() {
    try {
      if (!content.trim()) {
        showSnackbar('No content to save');
        return;
      }
      
      // タイトルを生成（最初の行か、日時を使用）
      const lines = content.trim().split('\n');
      const firstLine = lines[0]?.trim() || '';
      let title = firstLine;
      
      // 最初の行が空か、長すぎる場合は日時を使用
      if (!title || title.length > 100) {
        const now = new Date();
        title = `TextPad ${now.toLocaleDateString('ja-JP')} ${now.toLocaleTimeString('ja-JP')}`;
      }
      
      const result = await createMementoNote(title, content);
      
      if (result.success && result.data) {
        showSnackbar(
          'Saved to memento',
          'Open',
          () => handleOpenMemento(result.data!.id)
        );
      } else {
        showSnackbar(result.error || 'Failed to save to memento');
      }
    } catch (error) {
      showSnackbar('Error occurred while saving to memento');
    }
  }

  // コード整形
  async function handleFormatCode() {
    if (!content.trim()) {
      showSnackbar('No content to format');
      return;
    }

    try {
      const formattedContent = await formatCode(content);
      
      if (formattedContent !== content) {
        content = formattedContent;
        editorContentStore.set(formattedContent);
        isDirty = true;
        
        // 自動保存をトリガー
        handleContentChange({ detail: { value: formattedContent } } as CustomEvent);
        
        showSnackbar('Code formatted');
      } else {
        showSnackbar('No code found to format');
      }
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Failed to format code: ${errorMessage}`);
    }
  }
  
  // ファイル選択時の処理
  function handleFileSelected(event: CustomEvent<{ fileName: string; content: string }>) {
    const { fileName, content: fileContent } = event.detail;
    content = fileContent;
    originalContent = fileContent; // 読み込んだ内容を元の内容として保存
    isDirty = false; // 変更なしの状態にリセット
    editorContentStore.set(content);
    
    if (fileName !== 'current.md') {
      saveCurrentFile(content);
      showSnackbar(`Loaded ${fileName}`);
    }
  }
  
  // 音声入力の開始
  async function handleStartVoiceInput() {
    if (isListening) return;
    
    try {
      await invoke('start_speech_recognition');
      isListening = true;
      showSnackbar('Voice input started');
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Failed to start voice input: ${errorMessage}`);
    }
  }
  
  // 音声入力の停止
  async function handleStopVoiceInput() {
    if (!isListening) return;
    
    try {
      await invoke('stop_speech_recognition');
      isListening = false;
      interimTranscript = '';
      showSnackbar('Voice input stopped');
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Failed to stop voice input: ${errorMessage}`);
    }
  }

  // ヘルプダイアログを表示
  function handleShowHelp() {
    showHelpDialog = true;
  }

  // LLM に質問
  async function handleAskLLM() {
    console.log('🚀 handleAskLLM called from parent component');
    if (isLoadingLLM) return;
    
    const question = content.trim();
    if (!question) {
      showSnackbar('Please enter your question');
      return;
    }

    try {
      isLoadingLLM = true;
      const answer = await invoke('ask_llm', { question });
      
      const formattedAnswer = `\n\n# Response\n\n${answer}\n`;
      const newContent = content + formattedAnswer;
      content = newContent;
      editorContentStore.set(newContent);
      isDirty = true;
      
      // 自動保存をトリガー
      handleContentChange({ detail: { value: newContent } } as CustomEvent);
      
      showSnackbar('Added AI response');
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Failed to ask AI: ${errorMessage}`);
    } finally {
      isLoadingLLM = false;
    }
  }

  // 翻訳機能
  async function handleTranslate() {
    if (isLoadingTranslate) return;

    const text = content.trim();
    if (!text) {
      showSnackbar('Please enter text to translate');
      return;
    }

    try {
      isLoadingTranslate = true;
      const translatedText = await invoke<string>('translate_text', { text });

      // 翻訳結果をエディターに設定
      content = translatedText;
      editorContentStore.set(translatedText);
      isDirty = true;

      // 自動保存をトリガー
      handleContentChange({ detail: { value: translatedText } } as CustomEvent);

      showSnackbar('Translation completed');
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Translation failed: ${errorMessage}`);
    } finally {
      isLoadingTranslate = false;
    }
  }

  // クリーン機能
  async function handleCleanText() {
    if (isLoadingClean) return;

    const text = content.trim();
    if (!text) {
      showSnackbar('Please enter text to clean up');
      return;
    }

    try {
      isLoadingClean = true;
      const cleanedText = await invoke<string>('clean_text', { text });

      // クリーンアップ結果をエディターに設定
      content = cleanedText;
      editorContentStore.set(cleanedText);
      isDirty = true;

      // 自動保存をトリガー
      handleContentChange({ detail: { value: cleanedText } } as CustomEvent);

      showSnackbar('Text cleanup completed');
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Cleanup failed: ${errorMessage}`);
    } finally {
      isLoadingClean = false;
    }
  }

  // 読み上げ停止機能
  function stopReadAloud() {
    speechSynthesis.cancel();
    isReadingAloud = false;
    isLoadingReadAloud = false;
    showSnackbar('Reading stopped');
  }

  // 読み上げ機能
  async function handleReadAloud(event: CustomEvent<{ method: 'browser' | 'gemini' }>) {
    const method = event.detail.method;
    
    // 読み上げ中なら停止
    if (isReadingAloud) {
      stopReadAloud();
      return;
    }
    
    if (isLoadingReadAloud) return;
    
    const text = content.trim();
    if (!text) {
      showSnackbar('Please enter text to read aloud');
      return;
    }

    try {
      isLoadingReadAloud = true;
      isReadingAloud = true;
      
      // 音声の読み込みを待つ
      await new Promise<void>((resolve) => {
        let voices = speechSynthesis.getVoices();
        if (voices.length > 0) {
          resolve();
        } else {
          speechSynthesis.onvoiceschanged = () => {
            voices = speechSynthesis.getVoices();
            if (voices.length > 0) {
              resolve();
            }
          };
          // 5秒経っても読み込めない場合は諦める
          setTimeout(() => resolve(), 5000);
        }
      });
      
      // Rust 側で文節ごとに言語判定してグループ化
      const groupedSections = await invoke('read_text_aloud', { text }) as Array<[string, string]>;
      
      if (groupedSections.length === 0) {
        showSnackbar('No content to read aloud');
        return;
      }

      if (method === 'browser') {
        await handleBrowserReadAloud(groupedSections);
      } else if (method === 'gemini') {
        await handleGeminiReadAloud(groupedSections);
      }
      
      if (isReadingAloud) {
        showSnackbar('Reading completed');
      }
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`Failed to read aloud: ${errorMessage}`);
    } finally {
      isLoadingReadAloud = false;
      isReadingAloud = false;
    }
  }

  // ブラウザ API による読み上げ
  async function handleBrowserReadAloud(groupedSections: Array<[string, string]>) {
    showSnackbar(`Reading ${groupedSections.length} sections with browser voice...`);
    isLoadingReadAloud = false; // 読み上げ開始したらローディングは終了

    // 各グループを順番に読み上げ
    for (let i = 0; i < groupedSections.length; i++) {
      // 読み上げが停止されていたら中断
      if (!isReadingAloud) {
        console.log('Reading was stopped, breaking loop');
        break;
      }
      const [lang, sectionText] = groupedSections[i];
      console.log(`Section ${i + 1}: Language: ${lang}, Text: "${sectionText}"`);
      
      if (sectionText.trim()) {
        const utterance = new SpeechSynthesisUtterance(sectionText);
        
        // 適切な音声を選択
        const voices = speechSynthesis.getVoices();
        let selectedVoice = null;
        if (lang === 'ja') {
          // 日本語音声を探す
          selectedVoice = voices.find(voice => 
            voice.lang.startsWith('ja') || 
            voice.name.toLowerCase().includes('japanese') ||
            voice.name.toLowerCase().includes('kyoko') ||
            voice.name.toLowerCase().includes('otoya')
          );
          utterance.lang = 'ja-JP';
          console.log('Selected Japanese voice:', selectedVoice?.name || 'Default');
        } else {
          // 英語音声を探す
          selectedVoice = voices.find(voice => 
            voice.lang.startsWith('en') || 
            voice.name.toLowerCase().includes('english')
          );
          utterance.lang = 'en-US';
          console.log('Selected English voice:', selectedVoice?.name || 'Default');
        }
        
        if (selectedVoice) {
          utterance.voice = selectedVoice;
        }
        
        // 読み上げ設定
        utterance.rate = 0.6;
        utterance.pitch = 1.0;
        utterance.volume = 1.0;
        
        console.log(`Reading section ${i + 1} with lang: ${utterance.lang}, voice: ${utterance.voice?.name || 'default'}`);
        
        // 読み上げの完了を待つ
        await new Promise<void>((resolve, reject) => {
          utterance.onstart = () => {
            console.log(`Started reading section ${i + 1}`);
          };
          
          utterance.onend = () => {
            console.log(`Finished reading section ${i + 1}`);
            clearInterval(checkStopped);
            resolve();
          };
          
          utterance.onerror = (event) => {
            console.error(`Speech synthesis error for section ${i + 1}:`, event);
            // エラーでも次に進む
            clearInterval(checkStopped);
            resolve();
          };
          
          // 読み上げが停止された場合の処理
          const checkStopped = setInterval(() => {
            if (!isReadingAloud) {
              console.log(`Reading was stopped during section ${i + 1}`);
              clearInterval(checkStopped);
              resolve();
            }
          }, 100);
          
          speechSynthesis.speak(utterance);
        });
        
        // 各文節間に少し間隔を開ける
        await new Promise(resolve => setTimeout(resolve, 800));
      }
    }
  }

  // Gemini TTS による読み上げ
  async function handleOpenClipboardPalette() {
    try {
      await invoke('open_clipboard_palette', { content: content });
      showSnackbar('Clipboard palette launched');
    } catch (error) {
      console.error('Failed to open clipboard palette:', error);
      showSnackbar('Failed to launch clipboard palette');
    }
  }

  async function handleGeminiReadAloud(groupedSections: Array<[string, string]>) {
    showSnackbar('Generating speech via API...');

    setTimeout(() => {
      if (isReadingAloud) {
        showSnackbar(`Reading ${groupedSections.length} sections with Gemini TTS...`);
      }
    }, 500);
    
    isLoadingReadAloud = false; // 読み上げ開始したらローディングは終了

    // 各グループを順番に読み上げ
    for (let i = 0; i < groupedSections.length; i++) {
      // 読み上げが停止されていたら中断
      if (!isReadingAloud) {
        console.log('Reading was stopped, breaking loop');
        break;
      }
      
      const [lang, sectionText] = groupedSections[i];
      console.log(`Gemini TTS Section ${i + 1}: Language: ${lang}, Text: "${sectionText}"`);
      
      if (sectionText.trim()) {
        try {
          if (i > 0) {
            showSnackbar(`Generating speech via API... (section ${i + 1}/${groupedSections.length})`);
          }
          
          // Gemini TTS で音声を生成・再生（Rust側で処理）
          const voice = lang === 'ja' ? 'Kore' : 'Zephyr'; // 日本語には Kore、英語には Zephyr を使用
          
          console.log(`Generating and playing Gemini TTS for section ${i + 1}...`);
          
          // Rust側で音声生成と再生を実行
          await invoke('generate_speech_gemini', { 
            text: sectionText,
            voice
          });
          
          console.log(`Finished playing Gemini audio ${i + 1}`);
          
          // 読み上げが停止されていたら中断
          if (!isReadingAloud) {
            console.log('Reading was stopped');
            break;
          }
          
          // 各文節間に少し間隔を開ける
          await new Promise(resolve => setTimeout(resolve, 300));
          
        } catch (error) {
          console.error(`Gemini TTS error for section ${i + 1}:`, error);
          showSnackbar(`Failed to generate speech for section ${i + 1}`);
        }
      }
    }
  }
</script>

<div class="app-container">
  <!-- ツールバー -->
  <Toolbar
    {isReadingAloud}
    on:newFile={handleNewFile}
    on:openFileList={handleOpenFileList}
    on:copyToClipboard={handleCopyToClipboard}
    on:saveToMemento={handleSaveToMemento}
    on:formatCode={handleFormatCode}
    on:cleanText={handleCleanText}
    on:startVoiceInput={handleStartVoiceInput}
    on:stopVoiceInput={handleStopVoiceInput}
    on:translate={handleTranslate}
    on:readAloud={handleReadAloud}
    on:openClipboardPalette={handleOpenClipboardPalette}
    on:showHelp={handleShowHelp}
    on:openSettings={() => (showSettings = true)}
    on:askLLM={handleAskLLM}
  />
  
  <!-- 外部ファイルパスインジケーター -->
  {#if externalFilePath}
    <div class="flex items-center gap-1 px-2 py-0.5 bg-neutral-200 dark:bg-neutral-700 text-xs text-neutral-600 dark:text-neutral-400 border-b border-neutral-300 dark:border-neutral-600 flex-shrink-0">
      <i class="bi bi-file-earmark-text"></i>
      <span class="truncate flex-1" title={externalFilePath}>{externalFilePath}</span>
      <button
        class="px-1 rounded hover:bg-neutral-300 dark:hover:bg-neutral-600 text-neutral-500 dark:text-neutral-400"
        title="Close file and return to scratchpad"
        aria-label="Close"
        on:click={handleCloseExternalFile}
      >
        <i class="bi bi-x"></i>
      </button>
    </div>
  {/if}

  <!-- エディター -->
  <div class="editor-container">
    <AceEditor
      bind:this={aceEditor}
      bind:value={content}
      bind:isLoading={isLoadingAutoComplete}
      filePath={externalFilePath}
      on:change={handleContentChange}
      on:askLLM={handleAskLLM}
    />
    
    <!-- 音声入力中の表示 -->
    {#if isListening && interimTranscript}
      <div class="voice-input-overlay">
        <div class="voice-input-indicator">
          <i class="bi bi-mic-fill text-red-500 animate-pulse"></i>
          <span class="text-sm text-neutral-600 dark:text-neutral-300">
            {interimTranscript}
          </span>
        </div>
      </div>
    {/if}
    
    <!-- 通信インジケーター -->
    {#if isLoading}
      <div class="absolute right-2 bottom-2 z-10">
        <div class="w-4 h-4 border-2 border-blue-500 border-t-transparent rounded-full animate-spin"></div>
      </div>
    {/if}
  </div>
  
  <!-- ファイル一覧ダイアログ -->
  <FileList
    bind:show={showFileList}
    on:close={() => showFileList = false}
    on:fileSelected={handleFileSelected}
  />
  
  <!-- ヘルプダイアログ -->
  {#if showSettings}
    <SettingsModal onClose={() => (showSettings = false)} />
  {/if}

  <HelpDialog
    bind:show={showHelpDialog}
    on:close={() => showHelpDialog = false}
  />

  <!-- スナックバー -->
  <Snackbar
    bind:show={snackbarState.show}
    message={snackbarState.message}
    actionText={snackbarState.actionText}
    actionHandler={snackbarState.actionHandler}
    on:close={hideSnackbar}
  />
</div>

<style>
  .app-container {
    height: 100vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  
  .editor-container {
    flex: 1;
    overflow: hidden;
    position: relative;
  }
  
  .voice-input-overlay {
    position: absolute;
    bottom: 20px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 100;
    pointer-events: none;
  }
  
  .voice-input-indicator {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    background-color: rgba(255, 255, 255, 0.95);
    border: 1px solid rgba(0, 0, 0, 0.1);
    border-radius: 8px;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
    max-width: 400px;
  }
  
  :global(.dark) .voice-input-indicator {
    background-color: rgba(38, 38, 38, 0.95);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }
</style>
