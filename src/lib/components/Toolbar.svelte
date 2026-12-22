<script lang="ts">
  import { createEventDispatcher, onMount, onDestroy } from 'svelte';
  import { get } from 'svelte/store';
  import { editorStore } from '../stores/editorStore';
  import VoiceInputButton from './VoiceInputButton.svelte';
  import { spellCheckEnabled, toggleSpellCheck } from '../stores/spellCheckStore';

  const dispatch = createEventDispatcher<{
    newFile: void;
    toggleFileSidebar: void;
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
    openSettings: void;
  }>();

  let isRecording = $state(false);

  interface Props {
    isReadingAloud?: boolean;
    showFileSidebar: boolean;
  }

  let { isReadingAloud = false, showFileSidebar }: Props = $props();

  let showReadAloudMenu = $state(false);
  let readAloudButtonRef: HTMLButtonElement;

  function handleNewFile() {
    dispatch('newFile');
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
      handleReadAloud();
    } else {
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

  function handleOpenSettings() {
    dispatch('openSettings');
  }

  onMount(() => {
    document.addEventListener('click', handleClickOutside);
  });

  onDestroy(() => {
    document.removeEventListener('click', handleClickOutside);
  });

</script>

<style>
  @reference "tailwindcss";

  .toolbar-button {
    @apply flex items-center gap-1 text-sm px-1.5 py-1 text-neutral-700 rounded hover:bg-neutral-200 active:bg-neutral-300 transition-colors dark:text-neutral-300 dark:hover:bg-neutral-700 dark:active:bg-neutral-600;
  }

  .toolbar-button.spellcheck-on {
    @apply text-blue-700 bg-blue-100 hover:bg-blue-200 dark:text-blue-300 dark:bg-blue-900 dark:hover:bg-blue-800;
  }

  .menu-button {
    @apply flex items-center gap-2 px-3 py-2 text-sm text-neutral-700 dark:text-neutral-300 hover:bg-neutral-100 dark:hover:bg-neutral-700 w-full text-left;
  }
</style>

<div class="flex items-center justify-between f-full h-8 bg-neutral-100 border-b border-neutral-300 flex-shrink-0 dark:bg-neutral-800 dark:border-neutral-600">
  <div class="flex items-center ps-1">
    <button
      type="button"
      class="toolbar-button aria-expanded:bg-neutral-200 dark:aria-expanded:bg-neutral-700"
      on:click={() => dispatch('toggleFileSidebar')}
      aria-label="Toggle file sidebar"
      aria-expanded={showFileSidebar}
      aria-controls={showFileSidebar ? 'file-sidebar' : undefined}
      title={showFileSidebar ? 'Hide file sidebar' : 'Show file sidebar'}
      data-annotate="button-toggle-file-sidebar"
    >
      <i class="bi bi-layout-sidebar text-sm" aria-hidden="true"></i>
    </button>

    <button
      class="toolbar-button"
      on:click={handleNewFile}
      title="New File (Cmd+N)"
    >
      <i class="bi bi-file-plus text-sm"></i>
      <span class="hidden sm:inline">New</span>
    </button>

    <button
      class="toolbar-button"
      on:click={handleCopyToClipboard}
      title="Copy to Clipboard (Shift+Cmd+C)"
    >
      <i class="bi bi-clipboard text-sm"></i>
      <span class="hidden sm:inline">Copy</span>
    </button>

    <button
      class="toolbar-button"
      on:click={handleSaveToMemento}
      title="Save to memento"
    >
      <i class="bi bi-cloud-upload text-sm"></i>
      <span class="hidden sm:inline">memento</span>
    </button>

    <button
      class="toolbar-button"
      on:click={handleFormatCode}
      title="Format Code"
      data-annotate="button-format-code"
    >
      <i class="bi bi-braces text-sm"></i>
      <span class="hidden sm:inline">Format</span>
    </button>

    <button
      class="toolbar-button"
      on:click={handleCleanText}
      title="Clean Up Text"
      data-annotate="button-clean-text"
    >
      <i class="bi bi-eraser text-sm"></i>
      <span class="hidden sm:inline">Clean</span>
    </button>

    <div class="mx-1 w-px h-5 bg-neutral-300 dark:bg-neutral-600"></div>

    <VoiceInputButton
      {isRecording}
      on:start={handleVoiceInputStart}
      on:stop={handleVoiceInputStop}
    />

    <button
      class="toolbar-button"
      on:click={handleTranslate}
      title="Translate"
      data-annotate="button-translate"
    >
      <i class="bi bi-translate text-sm"></i>
      <span class="hidden sm:inline">Translate</span>
    </button>

    <div class="relative">
      <button
        bind:this={readAloudButtonRef}
        class="flex items-center gap-1 px-1.5 py-1 text-sm rounded transition-colors"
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
        title={isReadingAloud ? "Stop Reading" : "Read Aloud (Right-click to select method)"}
        data-annotate="button-read-aloud"
      >
        <i class="bi {isReadingAloud ? 'bi-stop-fill' : 'bi-volume-up'} text-sm"></i>
        <span class="hidden sm:inline">{isReadingAloud ? "Stop" : "Read"}</span>
      </button>

      {#if showReadAloudMenu && !isReadingAloud}
        <div class="absolute top-full left-0 mt-1 bg-white dark:bg-neutral-800 border border-neutral-300 dark:border-neutral-600 rounded shadow-lg z-50 min-w-max">
          <button
            class="menu-button"
            on:click={() => handleReadAloud('browser')}
          >
            <i class="bi bi-browser-edge text-sm"></i>
            Browser Voice
          </button>
          <button
            class="menu-button"
            on:click={() => handleReadAloud('gemini')}
          >
            <i class="bi bi-stars text-sm"></i>
            Gemini TTS
          </button>
        </div>
      {/if}
    </div>

    <button
      class="toolbar-button"
      on:click={handleOpenClipboardPalette}
      title="Clipboard Palette"
      data-annotate="button-clipboard-palette"
    >
      <i class="bi bi-clipboard text-sm"></i>
      <span class="hidden sm:inline">palette</span>
    </button>
  </div>
  <div class="flex gap-1 items-center pe-1">
    <!-- スペルチェックの ON / OFF (CYBERNEURA-DEV-1369)。ON の間は色を付ける -->
    <button
      class="toolbar-button"
      class:spellcheck-on={$spellCheckEnabled}
      on:click={toggleSpellCheck}
      aria-pressed={$spellCheckEnabled}
      title={$spellCheckEnabled
        ? "Spell check: ON (English, Markdown / plain text). Click to turn off"
        : "Spell check: OFF. Click to turn on"}
      data-annotate="button-toggle-spellcheck"
    >
      <i class="bi bi-spellcheck text-sm"></i>
      <span class="hidden sm:inline">Spell</span>
    </button>
    <button
      class="toolbar-button"
      on:click={handleOpenSettings}
      title="Settings (Cmd+,)"
      data-annotate="button-open-settings"
    >
      <i class="bi bi-gear text-sm"></i>
      <span class="hidden sm:inline">Settings</span>
    </button>
    <button
      class="toolbar-button"
      on:click={handleShowHelp}
      title="Help"
    >
      <i class="bi bi-question-circle text-sm"></i>
      <span class="hidden sm:inline">Help</span>
    </button>
  </div>
</div>
