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
  
  let aceEditor: AceEditor;
  let content = $state('');
  let showFileList = $state(false);
  let showHelpDialog = $state(false);
  let saveTimeoutId: number | null = null;
  let originalContent = $state(''); // ファイルから読み込んだ元の内容
  let isDirty = $state(false); // 内容が変更されたかどうか
  let isListening = $state(false);
  let interimTranscript = $state('');
  let isLoadingLLM = $state(false); // LLM 通信中フラグ
  let isLoadingAutoComplete = $state(false); // 自動補完通信中フラグ
  
  // ストアの状態を取得
  const snackbarState = $derived($snackbarStore);
  
  // 統合された通信インジケーター状態
  const isLoading = $derived(isLoadingLLM || isLoadingAutoComplete);
  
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
      showSnackbar('ファイルの読み込みに失敗しました');
    });
    
    // Tauri のイベントリスナーを設定（音声認識結果受信用）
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
      console.log('音声認識が開始されました');
    });
    
    listen('speech-recognition-stopped', () => {
      console.log('音声認識が停止されました');
      isListening = false;
      interimTranscript = '';
    });
    
    listen('speech-recognition-error', (event) => {
      const error = event.payload as { error: string };
      console.error('音声認識エラー:', error.error);
      isListening = false;
      interimTranscript = '';
    });
    
    // キーボードショートカットの設定
    const handleKeydown = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey) {
        if (event.key === 'n') {
          event.preventDefault();
          handleNewFile();
        } else if (event.key === 'c' && event.shiftKey) {
          event.preventDefault();
          handleCopyToClipboard();
        } else if (event.key === 'Enter') {
          event.preventDefault();
          handleAskLLM();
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
    
    // デバウンス処理で自動保存
    if (saveTimeoutId) {
      clearTimeout(saveTimeoutId);
    }
    
    saveTimeoutId = setTimeout(async () => {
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
      // 内容が変更されている場合のみファイルを保存
      if (content.trim() && isDirty) {
        const fileName = await createNewFile(content);
        const shortFileName = fileName.substring(0, 8) + '...';
        showSnackbar(
          `編集中のファイルは ~/.textpad/histories/${shortFileName}.md に保存しました`,
          '開く',
          async () => {
            const textpadDir = await getTextpadDir();
            const filePath = `${textpadDir}/histories/${fileName}`;
            await open(filePath);
          }
        );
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
      showSnackbar('ファイルの作成に失敗しました');
      console.error(error);
    }
  }
  
  // ファイル一覧を開く
  function handleOpenFileList() {
    showFileList = true;
  }
  
  // クリップボードにコピー
  async function handleCopyToClipboard() {
    try {
      console.log('クリップボードコピーを開始:', content);
      await writeText(content);
      console.log('クリップボードコピー成功');
      showSnackbar('クリップボードにコピーしました');
    } catch (error) {
      console.error('クリップボードコピーエラー:', error);
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`クリップボードへのコピーに失敗しました: ${errorMessage}`);
    }
  }
  
  // memento を標準ブラウザで開く
  async function handleOpenMemento(noteId: number) {
    try {
      const mementoUrl = `https://memento.ytyng.com/?n=${noteId}&g=47`;
      await open(mementoUrl);
      console.log('memento を開きました:', mementoUrl);
    } catch (error) {
      console.error('memento URL を開くのに失敗しました:', error);
      showSnackbar('ブラウザで memento を開くのに失敗しました');
    }
  }
  
  // memento に保存
  async function handleSaveToMemento() {
    try {
      if (!content.trim()) {
        showSnackbar('保存する内容がありません');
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
          'memento に保存しました',
          '開く',
          () => handleOpenMemento(result.data!.id)
        );
      } else {
        showSnackbar(result.error || 'memento への保存に失敗しました');
      }
    } catch (error) {
      console.error('memento save error:', error);
      showSnackbar('memento への保存中にエラーが発生しました');
    }
  }
  
  // ファイル選択時の処理
  function handleFileSelected(event: CustomEvent<{ fileName: string; content: string }>) {
    const { fileName, content: fileContent } = event.detail;
    content = fileContent;
    originalContent = fileContent; // 読み込んだ内容を元の内容として保存
    isDirty = false; // 変更なしの状態にリセット
    editorContentStore.set(content);
    
    // current.md でない場合は、現在の編集内容として保存
    if (fileName !== 'current.md') {
      saveCurrentFile(content);
      showSnackbar(`${fileName} を読み込みました`);
    }
  }
  
  // 音声入力の開始
  async function handleStartVoiceInput() {
    if (isListening) return;
    
    try {
      await invoke('start_speech_recognition');
      isListening = true;
      showSnackbar('音声入力を開始しました 🎤');
    } catch (error) {
      console.error('音声認識の開始に失敗:', error);
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`音声入力の開始に失敗しました: ${errorMessage}`);
    }
  }
  
  // 音声入力の停止
  async function handleStopVoiceInput() {
    if (!isListening) return;
    
    try {
      await invoke('stop_speech_recognition');
      isListening = false;
      interimTranscript = '';
      showSnackbar('音声入力を停止しました');
    } catch (error) {
      console.error('音声認識の停止に失敗:', error);
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`音声入力の停止に失敗しました: ${errorMessage}`);
    }
  }

  // ヘルプダイアログを表示
  function handleShowHelp() {
    showHelpDialog = true;
  }

  // LLM に質問
  async function handleAskLLM() {
    if (isLoadingLLM) return;
    
    const question = content.trim();
    if (!question) {
      showSnackbar('質問内容を入力してください');
      return;
    }

    try {
      isLoadingLLM = true;
      const answer = await invoke('ask_llm', { question });
      
      // 回答を Markdown 形式でエディターに追加
      const formattedAnswer = `\n\n# 返答\n\n${answer}\n`;
      const newContent = content + formattedAnswer;
      content = newContent;
      editorContentStore.set(newContent);
      isDirty = true;
      
      // 自動保存をトリガー
      handleContentChange({ detail: { value: newContent } } as CustomEvent);
      
      showSnackbar('AI からの回答を追加しました');
    } catch (error) {
      console.error('LLM question error:', error);
      const errorMessage = error instanceof Error ? error.message : String(error);
      showSnackbar(`AI への質問に失敗しました: ${errorMessage}`);
    } finally {
      isLoadingLLM = false;
    }
  }
</script>

<div class="app-container">
  <!-- ツールバー -->
  <Toolbar
    on:newFile={handleNewFile}
    on:openFileList={handleOpenFileList}
    on:copyToClipboard={handleCopyToClipboard}
    on:saveToMemento={handleSaveToMemento}
    on:startVoiceInput={handleStartVoiceInput}
    on:stopVoiceInput={handleStopVoiceInput}
    on:showHelp={handleShowHelp}
  />
  
  <!-- エディター -->
  <div class="editor-container">
    <AceEditor
      bind:this={aceEditor}
      bind:value={content}
      bind:isLoading={isLoadingAutoComplete}
      on:change={handleContentChange}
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
