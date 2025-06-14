<script lang="ts">
  import { createEventDispatcher, onMount } from 'svelte';
  import { getFileList, loadFile } from '../utils/fileUtils';
  
  export let show: boolean = false;
  
  const dispatch = createEventDispatcher<{
    close: void;
    fileSelected: { fileName: string; content: string };
  }>();
  
  let files: string[] = [];
  let loading = false;
  let error = '';
  
  // ファイル一覧を読み込み
  async function loadFileList() {
    try {
      loading = true;
      error = '';
      files = await getFileList();
    } catch (err) {
      error = 'ファイル一覧の読み込みに失敗しました';
      console.error(err);
    } finally {
      loading = false;
    }
  }
  
  // ファイルを選択
  async function selectFile(fileName: string) {
    try {
      loading = true;
      const content = await loadFile(fileName);
      dispatch('fileSelected', { fileName, content });
      show = false;
    } catch (err) {
      error = `ファイル "${fileName}" の読み込みに失敗しました`;
      console.error(err);
    } finally {
      loading = false;
    }
  }
  
  // ダイアログが表示されたときにファイル一覧を読み込み
  $: if (show) {
    loadFileList();
  }
  
  // ESC キーでダイアログを閉じる
  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      show = false;
      dispatch('close');
    }
  }
  
  // バックドロップクリックでダイアログを閉じる
  function handleBackdropClick(event: MouseEvent) {
    if (event.target === event.currentTarget) {
      show = false;
      dispatch('close');
    }
  }
  
  // ファイル名を整形（日時形式に変換）
  function formatFileName(fileName: string): string {
    if (fileName === 'current.md') {
      return '📝 現在編集中';
    }
    
    // UUID7 の場合、タイムスタンプを抽出して日時に変換
    const nameWithoutExt = fileName.replace('.md', '');
    try {
      // UUID7 の最初の48ビット（12文字）はミリ秒単位のタイムスタンプ
      const timestampHex = nameWithoutExt.substring(0, 12);
      const timestampMs = parseInt(timestampHex, 16);
      const date = new Date(timestampMs);
      
      if (!isNaN(date.getTime()) && date.getFullYear() > 1970) {
        return `📄 ${date.toISOString().split('T')[0]}`;
      }
    } catch (e) {
      // UUID7 でない場合はそのまま表示
    }
    
    return `📄 ${fileName}`;
  }
</script>

<!-- svelte-ignore a11y-no-noninteractive-element-interactions -->
{#if show}
  <div
    class="fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50"
    on:click={handleBackdropClick}
    on:keydown={handleKeydown}
    role="dialog"
    aria-modal="true"
    aria-labelledby="file-list-title"
    tabindex="-1"
  >
    <div class="bg-white dark:bg-neutral-800 rounded-xl shadow-2xl max-w-lg max-h-[80vh] w-[90vw] flex flex-col">
      <div class="flex items-center justify-between p-4 border-b border-neutral-200 dark:border-neutral-600">
        <h2 id="file-list-title" class="text-lg font-semibold text-neutral-900 dark:text-neutral-100 flex items-center gap-2">
          <i class="bi bi-list-ul"></i>
          ファイル一覧
        </h2>
        <button
          class="p-1 rounded hover:bg-neutral-100 dark:hover:bg-neutral-700 text-neutral-500 dark:text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200 transition-colors"
          on:click={() => { show = false; dispatch('close'); }}
          aria-label="閉じる"
        >
          <i class="bi bi-x text-lg"></i>
        </button>
      </div>
      
      <div class="flex-1 overflow-y-auto min-h-[200px]">
        {#if loading}
          <div class="flex items-center justify-center p-10 gap-2 text-neutral-500 dark:text-neutral-400">
            <i class="bi bi-arrow-clockwise animate-spin"></i>
            読み込み中...
          </div>
        {:else if error}
          <div class="flex items-center justify-center p-10 gap-2 text-red-500 dark:text-red-400">
            <i class="bi bi-exclamation-triangle"></i>
            {error}
          </div>
        {:else if files.length === 0}
          <div class="flex items-center justify-center p-10 gap-2 text-neutral-500 dark:text-neutral-400">
            <i class="bi bi-file-earmark"></i>
            ファイルがありません
          </div>
        {:else}
          <div class="py-2">
            {#each files as fileName}
              <button
                class="w-full flex items-center justify-between px-5 py-3 text-left hover:bg-neutral-50 dark:hover:bg-neutral-700 active:bg-neutral-100 dark:active:bg-neutral-600 text-neutral-900 dark:text-neutral-100 transition-colors"
                on:click={() => selectFile(fileName)}
              >
                <span class="flex-1 text-sm font-medium">
                  {formatFileName(fileName)}
                </span>
                <i class="bi bi-chevron-right text-xs text-neutral-400 dark:text-neutral-500"></i>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
  
  .animate-spin {
    animation: spin 1s linear infinite;
  }
</style>