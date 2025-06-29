<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { get } from 'svelte/store';
  import { editorStore } from '../stores/editorStore';
  import VoiceInputButton from './VoiceInputButton.svelte';

  const dispatch = createEventDispatcher<{
    newFile: void;
    openFileList: void;
    copyToClipboard: void;
    saveToMemento: void;
    startVoiceInput: void;
    stopVoiceInput: void;
    showHelp: void;
  }>();

  let isRecording = false;

  function handleNewFile() {
    dispatch('newFile');
  }

  function handleOpenFileList() {
    dispatch('openFileList');
  }

  function handleCopyToClipboard() {
    dispatch('copyToClipboard');
  }

  function handleSaveToMemento() {
    dispatch('saveToMemento');
  }

  function handleVoiceInputStart() {
    isRecording = true;
    dispatch('startVoiceInput');
  }

  function handleVoiceInputStop() {
    isRecording = false;
    dispatch('stopVoiceInput');
  }

  function handleShowHelp() {
    dispatch('showHelp');
  }

  function handleDebug() {
    console.log('Debug button clicked');

    // get() を使って一回だけエディターインスタンスを取得
    const aceEditorInstance = get(editorStore);
    if(!aceEditorInstance) {
      console.warn('ACE Editor instance is not available');
      return;
    }

    console.log('=== ACE Editor Debug Info ===');
    console.log('ACE Editor Instance:', aceEditorInstance);
    console.log('Editor content:', aceEditorInstance.getValue());
    console.log('Editor session:', aceEditorInstance.getSession());
    console.log('Cursor position:', aceEditorInstance.getCursorPosition());
    console.log('Selection range:', aceEditorInstance.getSelectionRange());
    console.log('Editor renderer:', aceEditorInstance.renderer);
    console.log('Editor options:', {
      fontSize: aceEditorInstance.getOption('fontSize'),
      fontFamily: aceEditorInstance.getOption('fontFamily'),
      wrap: aceEditorInstance.getOption('wrap')
    });

    // サジェスト機能のデバッグ
    const suggestionElements = document.querySelectorAll('.textpad-suggestion');
    console.log('Suggestion elements in DOM:', suggestionElements);

    // ゴーストテキストのテスト
    const currentPosition = aceEditorInstance.getCursorPosition();
    console.log('Current cursor position:', currentPosition);

    // ゴーストテキスト機能があるかチェック
    aceEditorInstance.setGhostText('🐛 Debug Mode\nテストゴーストテキスト\n改行も表示されるかな？', currentPosition);
    console.log('Ghost text set successfully');

    setTimeout(() => {
      aceEditorInstance.removeGhostText();
      console.log('Ghost text cleared');
    }, 3000);

  }
</script>

<div class="flex items-center justify-between f-full h-8 px-2 bg-neutral-100 border-b border-neutral-300 flex-shrink-0 dark:bg-neutral-800 dark:border-neutral-600">
  <div class="flex gap-1 items-center">
    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleNewFile}
      title="新規作成 (Cmd+N)"
    >
      <i class="bi bi-file-plus text-sm"></i>
      <span class="hidden sm:inline">新規</span>
    </button>

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleOpenFileList}
      title="履歴"
    >
      <i class="bi bi-list-ul text-sm"></i>
      <span class="hidden sm:inline">履歴</span>
    </button>

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleCopyToClipboard}
      title="クリップボードにコピー (Shift+Cmd+C)"
    >
      <i class="bi bi-clipboard text-sm"></i>
      <span class="hidden sm:inline">コピー</span>
    </button>

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleSaveToMemento}
      title="memento に保存"
    >
      <i class="bi bi-cloud-upload text-sm"></i>
      <span class="hidden sm:inline">memento</span>
    </button>

    <div class="mx-1 w-px h-5 bg-neutral-300 dark:bg-neutral-600"></div>

    <VoiceInputButton
      {isRecording}
      on:start={handleVoiceInputStart}
      on:stop={handleVoiceInputStop}
    />
  </div>
  <div class="flex gap-1 items-center">
    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleShowHelp}
      title="ヘルプ"
    >
      <i class="bi bi-question-circle text-sm"></i>
      <span class="hidden sm:inline">ヘルプ</span>
    </button>

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleDebug}
      title="Debug"
    >
      <i class="bi bi-bug text-sm"></i>
      <span class="hidden sm:inline">Debug</span>
    </button>
  </div>
</div>
