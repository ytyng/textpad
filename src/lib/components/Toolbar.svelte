<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  
  const dispatch = createEventDispatcher<{
    newFile: void;
    openFileList: void;
    copyToClipboard: void;
    saveToMemento: void;
  }>();
  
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
</script>

<div class="flex items-center justify-start h-9 px-2 bg-neutral-100 border-b border-neutral-300 flex-shrink-0 dark:bg-neutral-800 dark:border-neutral-600">
  <div class="flex gap-1">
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
      title="ファイル一覧"
    >
      <i class="bi bi-list-ul text-sm"></i>
      <span class="hidden sm:inline">一覧</span>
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
  </div>
</div>