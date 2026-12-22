<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import {
    ensureHistoriesDir,
    formatFilePreview,
    getFileList,
    getHistoriesDir,
    loadFilePreview
  } from '../utils/fileUtils';
  import { getDateTimeString, humanReadableTime } from '../utils/dateTime';

  interface Props {
    show: boolean;
    activeFileName: string | null;
    scratchpadActive: boolean;
    switching: boolean;
    onSelectFile: (fileName: string | null) => void;
  }

  let { show, activeFileName, scratchpadActive, switching, onSelectFile }: Props = $props();
  let files = $state<{ name: string; date: Date | null }[]>([]);
  let loading = $state(false);
  let error = $state('');
  let revealError = $state('');
  let filePreviews = $state<Record<string, string>>({});
  let summaries = $state<Record<string, string>>({});
  let loadVersion = 0;

  const fileRowClass = 'block w-full rounded px-2 py-1.5 text-left hover:bg-neutral-200/70 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-blue-600 dark:hover:bg-neutral-700 aria-[current=true]:bg-blue-100 aria-[current=true]:text-blue-950 dark:aria-[current=true]:bg-blue-900/60 dark:aria-[current=true]:text-blue-100';

  onMount(() => {
    let unlisten: UnlistenFn | undefined;
    let destroyed = false;
    listen<{ file_name: string; summary: string }>('history-summary-generated', ({ payload }) => {
      summaries[payload.file_name] = payload.summary;
    }).then((stop) => {
      if (destroyed) stop();
      else unlisten = stop;
    }).catch((err) => console.error('Failed to listen for history summaries:', err));

    return () => {
      destroyed = true;
      unlisten?.();
      loadVersion++;
    };
  });

  $effect(() => {
    if (show) {
      revealError = '';
      reload();
    }
  });

  export async function reload() {
    const version = ++loadVersion;
    loading = true;
    error = '';
    filePreviews = {};
    try {
      const names = await getFileList();
      if (version !== loadVersion) return;
      files = names.map((name) => ({ name, date: getFileDate(name) }));
      if (names.length === 0) return;

      // 要約の生成やプレビューの読み込み中もファイルを選べるようにする
      invoke<Record<string, string>>('get_history_summaries', { fileNames: names }).then((loaded) => {
        if (version === loadVersion) Object.assign(summaries, loaded);
      }).catch((err) => console.error('Failed to load history summaries:', err));

      for (const name of names) {
        loadFilePreview(name).then((preview) => {
          if (version === loadVersion) filePreviews[name] ??= preview;
        }).catch((err) => console.error(`Failed to load preview for ${name}:`, err));
      }
    } catch (err) {
      if (version === loadVersion) error = 'Failed to load files';
      console.error(err);
    } finally {
      if (version === loadVersion) loading = false;
    }
  }

  export function updatePreview(fileName: string, content: string) {
    filePreviews[fileName] = formatFilePreview(content);
  }

  function getFileDate(fileName: string): Date | null {
    const match = /^([0-9a-f]{8})-([0-9a-f]{4})-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\.md$/i.exec(fileName);
    if (!match) return null;
    const date = new Date(parseInt(match[1] + match[2], 16));
    return date.getFullYear() >= 2020 && date.getTime() <= Date.now() + 86400000 ? date : null;
  }

  async function revealInFinder() {
    revealError = '';
    try {
      await ensureHistoriesDir();
      await revealItemInDir(await getHistoriesDir());
    } catch (err) {
      revealError = 'Failed to reveal in Finder';
      console.error('Failed to reveal in Finder:', err);
    }
  }
</script>

{#if show}
  <aside
    id="file-sidebar"
    aria-labelledby="file-sidebar-title"
    class="flex w-64 max-w-[46%] shrink-0 flex-col border-r border-neutral-300 bg-neutral-50 text-neutral-900 dark:border-neutral-600 dark:bg-neutral-800 dark:text-neutral-100"
  >
    <div class="flex items-center justify-between gap-2 border-b border-neutral-200 px-3 py-1.5 dark:border-neutral-700">
      <h2 id="file-sidebar-title" class="text-sm font-semibold">Files</h2>
      <button
        type="button"
        class="rounded px-1.5 py-0.5 text-sm text-neutral-600 hover:bg-neutral-200 dark:text-neutral-300 dark:hover:bg-neutral-700"
        onclick={revealInFinder}
        aria-label="Reveal in Finder"
        title="Reveal in Finder"
        data-annotate="button-reveal-files"
      >
        <i class="bi bi-folder2-open" aria-hidden="true"></i>
      </button>
    </div>

    {#if revealError}
      <p role="alert" class="px-3 py-2 text-xs text-red-700 dark:text-red-400">{revealError}</p>
    {/if}

    <div class="border-b border-neutral-200 p-1.5 dark:border-neutral-700">
      <button
        type="button"
        class={fileRowClass}
        aria-current={scratchpadActive ? 'true' : undefined}
        disabled={switching}
        onclick={() => onSelectFile(null)}
        data-annotate="button-open-scratchpad"
      >
        <span class="flex items-center gap-2">
          <i class="bi bi-pencil-square" aria-hidden="true"></i>
          <span class="truncate text-sm font-medium">Scratchpad</span>
        </span>
      </button>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto p-1.5">
      {#if error}
        <p role="alert" class="px-2 py-3 text-xs text-red-700 dark:text-red-400">{error}</p>
      {:else if files.length === 0}
        <p role="status" class="px-2 py-3 text-xs text-neutral-500 dark:text-neutral-400">
          {loading ? 'Loading files…' : 'No saved files yet'}
        </p>
      {:else}
        <ul>
          {#each files as { name, date } (name)}
            <li>
              <button
                type="button"
                class={fileRowClass}
                aria-current={activeFileName === name ? 'true' : undefined}
                disabled={switching}
                onclick={() => onSelectFile(name)}
                data-annotate="button-open-saved-file"
              >
                <span class="flex items-center gap-2">
                  <i class="bi bi-file-earmark-text shrink-0" aria-hidden="true"></i>
                  <span class="truncate text-sm font-medium" title={summaries[name] ? 'Saved summary' : name}>
                    {summaries[name] ?? name}
                  </span>
                </span>
                {#if summaries[name] || date}
                  <span class="mt-0.5 flex items-baseline gap-1.5 text-xs text-neutral-500 dark:text-neutral-400">
                    {#if summaries[name]}
                      <span class="truncate" title={name}>{name}</span>
                    {/if}
                    {#if date}
                      <time class="shrink-0" datetime={date.toISOString()} title={getDateTimeString(date)}>
                        {humanReadableTime(date.getTime(), 'en')}
                      </time>
                    {/if}
                  </span>
                {/if}
                {#if filePreviews[name]}
                  <span class="mt-1 line-clamp-3 text-xs leading-relaxed whitespace-pre-line wrap-anywhere text-neutral-600 dark:text-neutral-400">
                    {filePreviews[name]}
                  </span>
                {/if}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </aside>
{/if}
