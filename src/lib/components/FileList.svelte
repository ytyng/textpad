<script lang="ts">
  import { createEventDispatcher, onMount } from 'svelte';
  import { getFileList, loadFile, loadFilePreview, loadCurrentFile } from '../utils/fileUtils';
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

  // ファイル一覧を読み込み
  async function loadFileList() {
    try {
      loading = true;
      error = '';
      files = await getFileList();

      // current.md も含める
      files.unshift('current.md');

      // プレビューと日時をクリア
      filePreviews.clear();
      fileDates.clear();

      // 各ファイルのプレビューと日時を非同期で読み込み
      files.forEach(async (fileName) => {
        try {
          let preview: string;
          let date: Date;
          
          if (fileName === 'current.md') {
            // 現在編集中ファイルはプレビューを表示しない
            date = new Date(); // current.md は現在時刻
          } else {
            preview = await loadFilePreview(fileName);
            // UUID7 からタイムスタンプを抽出
            date = extractDateFromUUID7(fileName);
            filePreviews.set(fileName, preview);
          }
          
          fileDates.set(fileName, date);
          filePreviews = filePreviews; // Svelte の reactivity をトリガー
          fileDates = fileDates;
        } catch (err) {
          console.error(`Failed to load preview for ${fileName}:`, err);
        }
      });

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
      let content: string;
      if (fileName === 'current.md') {
        content = await loadCurrentFile();
      } else {
        content = await loadFile(fileName);
      }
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

  // UUID7 ファイル名から日時を抽出
  function extractDateFromUUID7(fileName: string): Date {
    const nameWithoutExt = fileName.replace('.md', '');
    
    try {
      // UUID7 の形式: XXXXXXXX-XXXX-7XXX-XXXX-XXXXXXXXXXXX
      // 最初の48ビット（12文字）がUnixタイムスタンプ（ミリ秒）
      
      // ハイフンを削除してから処理
      const uuidWithoutHyphens = nameWithoutExt.replace(/-/g, '');
      
      // 最初の12文字（48ビット）を取得
      const timestampHex = uuidWithoutHyphens.substring(0, 12);
      
      // 16進数からミリ秒タイムスタンプに変換
      const timestampMs = parseInt(timestampHex, 16);
      
      // デバッグログ（一時的）
      if (fileName !== 'current.md') {
        console.log('UUID7 parsing:', {
          fileName,
          nameWithoutExt,
          uuidWithoutHyphens,
          timestampHex,
          timestampMs,
          timestampMsInSeconds: timestampMs / 1000,
          date: new Date(timestampMs),
          dateCheck: {
            year: new Date(timestampMs).getFullYear(),
            isValid: !isNaN(new Date(timestampMs).getTime())
          }
        });
      }
      
      const date = new Date(timestampMs);
      
      // 妥当な日付かチェック（1970年以降、未来過ぎない）
      if (!isNaN(date.getTime()) && 
          date.getFullYear() >= 2020 && 
          date.getTime() <= Date.now() + 86400000) { // 1日先まで許容
        return date;
      }
    } catch (e) {
      console.error('Failed to extract date from UUID7:', e);
    }
    
    // フォールバック: 現在時刻を返す
    console.warn('Falling back to current time for:', fileName);
    return new Date();
  }
  
  // ファイル名を整形（日時形式に変換）
  function formatFileName(fileName: string): string {
    if (fileName === 'current.md') {
      return '📝 現在編集中';
    }
    
    return `📄 ${fileName.replace('.md', '')}`;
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
          履歴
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
                class="w-full flex flex-col items-start px-5 py-3 text-left hover:bg-neutral-50 dark:hover:bg-neutral-700 active:bg-neutral-100 dark:active:bg-neutral-600 text-neutral-900 dark:text-neutral-100 transition-colors overflow-hidden"
                on:click={() => selectFile(fileName)}
              >
                <div class="w-full flex items-center justify-between min-w-0">
                  <div class="flex-1 min-w-0">
                    <div class="text-sm font-medium truncate">
                      {formatFileName(fileName)}
                    </div>
                    {#if fileDates.has(fileName)}
                      <div class="text-xs text-neutral-500 dark:text-neutral-400 mt-0.5 truncate">
                        {getDateTimeString(fileDates.get(fileName))}
                        <span class="ml-2 text-neutral-400 dark:text-neutral-500">
                          ({humanReadableTime(fileDates.get(fileName).getTime(), 'ja')})
                        </span>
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
