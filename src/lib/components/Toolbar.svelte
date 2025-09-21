<script lang="ts">
  import { createEventDispatcher, onMount, onDestroy } from 'svelte';
  import { get } from 'svelte/store';
  import { editorStore } from '../stores/editorStore';
  import VoiceInputButton from './VoiceInputButton.svelte';

  const dispatch = createEventDispatcher<{
    newFile: void;
    openFileList: void;
    copyToClipboard: void;
    saveToMemento: void;
    formatCode: void;
    cleanText: void;
    startVoiceInput: void;
    stopVoiceInput: void;
    translate: void;
    readAloud: { method: 'browser' | 'gemini' };
    openClipboardPalette: void;
    showHelp: void;
  }>();

  let isRecording = $state(false);
  
  interface Props {
    isReadingAloud?: boolean;
  }
  
  let { isReadingAloud = false }: Props = $props();
  
  let showReadAloudMenu = $state(false);
  let readAloudButtonRef: HTMLButtonElement;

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

  function handleFormatCode() {
    dispatch('formatCode');
  }

  function handleCleanText() {
    dispatch('cleanText');
  }

  function handleVoiceInputStart() {
    isRecording = true;
    dispatch('startVoiceInput');
  }

  function handleVoiceInputStop() {
    isRecording = false;
    dispatch('stopVoiceInput');
  }

  function handleTranslate() {
    dispatch('translate');
  }

  function handleReadAloud(method: 'browser' | 'gemini' = 'browser') {
    dispatch('readAloud', { method });
    showReadAloudMenu = false;
  }

  function handleReadAloudClick() {
    if (isReadingAloud) {
      // 読み上げ中なら停止
      handleReadAloud();
    } else {
      // デフォルトはブラウザ API
      handleReadAloud('browser');
    }
  }

  function handleReadAloudContextMenu(event: MouseEvent) {
    event.preventDefault();
    if (!isReadingAloud) {
      showReadAloudMenu = !showReadAloudMenu;
    }
  }

  function handleClickOutside(event: MouseEvent) {
    if (readAloudButtonRef && !readAloudButtonRef.contains(event.target as Node)) {
      showReadAloudMenu = false;
    }
  }

  function handleOpenClipboardPalette() {
    dispatch('openClipboardPalette');
  }

  function handleShowHelp() {
    dispatch('showHelp');
  }

  onMount(() => {
    document.addEventListener('click', handleClickOutside);
  });

  onDestroy(() => {
    document.removeEventListener('click', handleClickOutside);
  });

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

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleFormatCode}
      title="コード整形"
      data-annotate="button-format-code"
    >
      <i class="bi bi-braces text-sm"></i>
      <span class="hidden sm:inline">整形</span>
    </button>

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleCleanText}
      title="テキストをクリーンアップ"
      data-annotate="button-clean-text"
    >
      <i class="bi bi-eraser text-sm"></i>
      <span class="hidden sm:inline">クリーン</span>
    </button>

    <div class="mx-1 w-px h-5 bg-neutral-300 dark:bg-neutral-600"></div>

    <VoiceInputButton
      {isRecording}
      on:start={handleVoiceInputStart}
      on:stop={handleVoiceInputStop}
    />

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleTranslate}
      title="翻訳"
      data-annotate="button-translate"
    >
      <i class="bi bi-translate text-sm"></i>
      <span class="hidden sm:inline">翻訳</span>
    </button>

    <div class="relative">
      <button
        bind:this={readAloudButtonRef}
        class="flex items-center gap-1 px-2.5 py-1 text-sm rounded transition-colors"
        class:text-neutral-700={!isReadingAloud}
        class:hover:bg-neutral-200={!isReadingAloud}
        class:active:bg-neutral-300={!isReadingAloud}
        class:dark:text-neutral-300={!isReadingAloud}
        class:dark:hover:bg-neutral-700={!isReadingAloud}
        class:dark:active:bg-neutral-600={!isReadingAloud}
        class:text-red-600={isReadingAloud}
        class:bg-red-50={isReadingAloud}
        class:hover:bg-red-100={isReadingAloud}
        class:dark:text-red-400={isReadingAloud}
        class:dark:bg-red-900={isReadingAloud}
        class:dark:hover:bg-red-800={isReadingAloud}
        on:click={handleReadAloudClick}
        on:contextmenu={handleReadAloudContextMenu}
        title={isReadingAloud ? "読み上げ停止" : "読み上げ（右クリックで方式選択）"}
        data-annotate="button-read-aloud"
      >
        <i class="bi {isReadingAloud ? 'bi-stop-fill' : 'bi-volume-up'} text-sm"></i>
        <span class="hidden sm:inline">{isReadingAloud ? "停止" : "読み上げ"}</span>
      </button>

      {#if showReadAloudMenu && !isReadingAloud}
        <div class="absolute top-full left-0 mt-1 bg-white dark:bg-neutral-800 border border-neutral-300 dark:border-neutral-600 rounded shadow-lg z-50 min-w-max">
          <button
            class="flex items-center gap-2 px-3 py-2 text-sm text-neutral-700 dark:text-neutral-300 hover:bg-neutral-100 dark:hover:bg-neutral-700 w-full text-left"
            on:click={() => handleReadAloud('browser')}
          >
            <i class="bi bi-browser-edge text-sm"></i>
            ブラウザ音声
          </button>
          <button
            class="flex items-center gap-2 px-3 py-2 text-sm text-neutral-700 dark:text-neutral-300 hover:bg-neutral-100 dark:hover:bg-neutral-700 w-full text-left"
            on:click={() => handleReadAloud('gemini')}
          >
            <i class="bi bi-stars text-sm"></i>
            Gemini TTS
          </button>
        </div>
      {/if}
    </div>

    <button
      class="flex items-center gap-1 px-2.5 py-1 text-sm text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600"
      on:click={handleOpenClipboardPalette}
      title="クリップボードパレット"
      data-annotate="button-clipboard-palette"
    >
      <i class="bi bi-clipboard text-sm"></i>
      <span class="hidden sm:inline">palette</span>
    </button>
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
  </div>
</div>
