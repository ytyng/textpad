<script lang="ts">
  import { createEventDispatcher, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { getFileList, loadFile, loadFilePreview, getHistoriesDir, ensureHistoriesDir } from '../utils/fileUtils';
  import { getDateTimeString } from '../svelteutils/date';
  import { humanReadableTime } from '../svelteutils/time';

  export let show: boolean = false;

  const dispatch = createEventDispatcher<{
    close: void;
    fileSelected: { fileName: string; content: string };
  }>();

  let files: string[] = [];
  let loading = false;
  let error = '';
  let filePreviews: Map<string, string> = new Map();
  let fileDates: Map<string, Date> = new Map();
  // LLM で作ったファイル内容の要約 (ファイル名 → 要約)。未生成のものは Rust 側が
  // バックグラウンドで作り、history-summary-generated イベントで届く
  let fileSummaries: Map<string, string> = new Map();

  // 要約は一覧を閉じた後に届いても次に開いた時に表から読めるので、購読はコンポーネントの寿命に合わせる
  let unlistenSummary: UnlistenFn | null = null;
  let destroyed = false;
  listen<{ file_name: string; summary: string }>('history-summary-generated', (event) => {
    fileSummaries.set(event.payload.file_name, event.payload.summary);
    fileSummaries = fileSummaries;
  })
    .then((unlisten) => {
      if (destroyed) unlisten();
      else unlistenSummary = unlisten;
    })
    .catch((err) => console.error('Failed to listen for history summaries:', err));

  onDestroy(() => {
    destroyed = true;
    unlistenSummary?.();
  });

  async function loadSummaries(fileNames: string[]) {
    try {
      const summaries = await invoke<Record<string, string>>('get_history_summaries', { fileNames });
      for (const [fileName, summary] of Object.entries(summaries)) {
        fileSummaries.set(fileName, summary);
      }
      fileSummaries = fileSummaries;
    } catch (err) {
      console.error('Failed to load history summaries:', err);
    }
  }

  async function loadFileList() {
    try {
      loading = true;
      error = '';
      files = await getFileList();

      filePreviews.clear();
      fileDates.clear();

      // 待たない。要約が無くても一覧はすぐに出す
      loadSummaries(files);

      files.forEach(async (fileName) => {
        try {
          const preview = await loadFilePreview(fileName);
          const date = extractDateFromUUID7(fileName);
          
          filePreviews.set(fileName, preview);
          fileDates.set(fileName, date);
          filePreviews = filePreviews;
          fileDates = fileDates;
        } catch (err) {
          console.error(`Failed to load preview for ${fileName}:`, err);
        }
      });

    } catch (err) {
      error = 'Failed to load file list';
      console.error(err);
    } finally {
      loading = false;
    }
  }

  async function selectFile(fileName: string) {
    try {
      loading = true;
      const content = await loadFile(fileName);
      dispatch('fileSelected', { fileName, content });
      show = false;
    } catch (err) {
      error = `Failed to load file "${fileName}"`;
      console.error(err);
    } finally {
      loading = false;
    }
  }

  // 一覧表示 (error) とは分離した Reveal in Finder 専用のエラー。
  // 共有の error を使うと失敗時にロード済みの一覧が丸ごと消えてしまう。
  let revealError = '';

  async function revealInFinder() {
    try {
      revealError = '';
      await ensureHistoriesDir();
      const historiesDir = await getHistoriesDir();
      await revealItemInDir(historiesDir);
    } catch (err) {
      revealError = 'Failed to reveal in Finder';
      console.error('Failed to reveal in Finder:', err);
    }
  }

  $: if (show) {
    revealError = '';
    loadFileList();
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      show = false;
      dispatch('close');
    }
  }

  function handleBackdropClick(event: MouseEvent) {
    if (event.target === event.currentTarget) {
      show = false;
      dispatch('close');
    }
  }

  function extractDateFromUUID7(fileName: string): Date {
    const nameWithoutExt = fileName.replace('.md', '');
    
    try {
      const uuidWithoutHyphens = nameWithoutExt.replace(/-/g, '');
      const timestampHex = uuidWithoutHyphens.substring(0, 12);
      const timestampMs = parseInt(timestampHex, 16);
      const date = new Date(timestampMs);

      if (!isNaN(date.getTime()) &&
          date.getFullYear() >= 2020 &&
          date.getTime() <= Date.now() + 86400000) {
        return date;
      }
    } catch (e) {
      console.error('Failed to extract date from UUID7:', e);
    }
    
    return new Date();
  }
  
  // 要約があればそれを、無ければ (生成前・生成失敗) UUID のファイル名を出す。
  // summaries を引数で受けるのは、テンプレートが要約の更新で描き直されるようにするため
  function formatFileName(fileName: string, summaries: Map<string, string>): string {
    return `📄 ${summaries.get(fileName) ?? fileName.replace('.md', '')}`;
  }
</script>

<!-- svelte-ignore a11y-no-noninteractive-element-interactions -->
{#if show}
  <div
    class="fixed inset-0 bg-black/70 backdrop-blur-xs flex items-center justify-center z-50"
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
          History
        </h2>
        <div class="flex items-center gap-1">
          <button
            class="p-1 rounded hover:bg-neutral-100 dark:hover:bg-neutral-700 text-neutral-500 dark:text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200 transition-colors"
            on:click={revealInFinder}
            aria-label="Reveal in Finder"
            title="Reveal in Finder"
          >
            <i class="bi bi-folder2-open text-lg"></i>
          </button>
          <button
            class="p-1 rounded hover:bg-neutral-100 dark:hover:bg-neutral-700 text-neutral-500 dark:text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200 transition-colors"
            on:click={() => { show = false; dispatch('close'); }}
            aria-label="Close"
          >
            <i class="bi bi-x text-lg"></i>
          </button>
        </div>
      </div>

      {#if revealError}
        <div class="px-4 py-2 text-xs text-red-500 dark:text-red-400 border-b border-neutral-200 dark:border-neutral-600 flex items-center gap-2">
          <i class="bi bi-exclamation-triangle"></i>
          {revealError}
        </div>
      {/if}

      <div class="flex-1 overflow-y-auto min-h-[200px]">
        {#if loading}
          <div class="flex items-center justify-center p-10 gap-2 text-neutral-500 dark:text-neutral-400">
            <i class="bi bi-arrow-clockwise animate-spin"></i>
            Loading...
          </div>
        {:else if error}
          <div class="flex items-center justify-center p-10 gap-2 text-red-500 dark:text-red-400">
            <i class="bi bi-exclamation-triangle"></i>
            {error}
          </div>
        {:else if files.length === 0}
          <div class="flex items-center justify-center p-10 gap-2 text-neutral-500 dark:text-neutral-400">
            <i class="bi bi-file-earmark"></i>
            No files found
          </div>
        {:else}
          <div class="py-2">
            {#each files as fileName}
              <button
                class="w-full flex flex-col items-start px-5 py-3 text-left hover:bg-neutral-50 dark:hover:bg-neutral-700 active:bg-neutral-100 dark:active:bg-neutral-600 text-neutral-900 dark:text-neutral-100 transition-colors overflow-hidden"
                on:click={() => selectFile(fileName)}
              >
                <div class="w-full flex items-center justify-between min-w-0">
                  <div class="flex-1 min-w-0">
                    <div class="text-sm font-medium truncate" title={fileName}>
                      {formatFileName(fileName, fileSummaries)}
                    </div>
                    {#if fileDates.has(fileName)}
                      <div class="text-xs text-neutral-500 dark:text-neutral-400 mt-0.5 truncate">
                        {getDateTimeString(fileDates.get(fileName))}
                        <span class="ml-2 text-neutral-400 dark:text-neutral-500">
                          ({humanReadableTime(fileDates.get(fileName).getTime(), 'en')})
                        </span>
                        {#if fileSummaries.has(fileName)}
                          <span class="ml-2 text-neutral-400 dark:text-neutral-500">
                            {fileName.substring(0, 8)}
                          </span>
                        {/if}
                      </div>
                    {/if}
                    {#if filePreviews.has(fileName) && filePreviews.get(fileName)}
                      <div class="text-xs text-neutral-500 dark:text-neutral-400 mt-1 truncate break-all">
                        {filePreviews.get(fileName)}
                      </div>
                    {/if}
                  </div>
                  <div class="flex-shrink-0 ml-2">
                    <i class="bi bi-chevron-right text-xs text-neutral-400 dark:text-neutral-500"></i>
                  </div>
                </div>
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
