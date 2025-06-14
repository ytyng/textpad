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
      // UUID7 の最初の48ビット（12文字）はタイムスタンプ
      const timestampHex = nameWithoutExt.substring(0, 12);
      const timestamp = parseInt(timestampHex, 16);
      const date = new Date(timestamp);
      
      if (!isNaN(date.getTime())) {
        return `📄 ${date.toLocaleString('ja-JP')}`;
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
    class="file-list-backdrop"
    on:click={handleBackdropClick}
    on:keydown={handleKeydown}
    role="dialog"
    aria-modal="true"
    aria-labelledby="file-list-title"
    tabindex="-1"
  >
    <div class="file-list-dialog">
      <div class="file-list-header">
        <h2 id="file-list-title">
          <i class="bi bi-list-ul"></i>
          ファイル一覧
        </h2>
        <button
          class="file-list-close-button"
          on:click={() => { show = false; dispatch('close'); }}
          aria-label="閉じる"
        >
          <i class="bi bi-x"></i>
        </button>
      </div>
      
      <div class="file-list-content">
        {#if loading}
          <div class="file-list-loading">
            <i class="bi bi-arrow-clockwise spin"></i>
            読み込み中...
          </div>
        {:else if error}
          <div class="file-list-error">
            <i class="bi bi-exclamation-triangle"></i>
            {error}
          </div>
        {:else if files.length === 0}
          <div class="file-list-empty">
            <i class="bi bi-file-earmark"></i>
            ファイルがありません
          </div>
        {:else}
          <div class="file-list-items">
            {#each files as fileName}
              <button
                class="file-list-item"
                on:click={() => selectFile(fileName)}
              >
                <span class="file-list-item-name">
                  {formatFileName(fileName)}
                </span>
                <i class="bi bi-chevron-right"></i>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .file-list-backdrop {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    background-color: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1001;
  }
  
  .file-list-dialog {
    background: white;
    border-radius: 12px;
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.3);
    max-width: 500px;
    max-height: 80vh;
    width: 90vw;
    display: flex;
    flex-direction: column;
  }
  
  .file-list-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 20px;
    border-bottom: 1px solid #e9ecef;
  }
  
  .file-list-header h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    color: #343a40;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  
  .file-list-close-button {
    background: none;
    border: none;
    cursor: pointer;
    padding: 4px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    color: #6c757d;
  }
  
  .file-list-close-button:hover {
    background-color: #f8f9fa;
    color: #343a40;
  }
  
  .file-list-content {
    flex: 1;
    overflow-y: auto;
    min-height: 200px;
  }
  
  .file-list-loading,
  .file-list-error,
  .file-list-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 40px 20px;
    gap: 8px;
    color: #6c757d;
    font-size: 14px;
  }
  
  .file-list-error {
    color: #dc3545;
  }
  
  .spin {
    animation: spin 1s linear infinite;
  }
  
  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
  
  .file-list-items {
    padding: 8px 0;
  }
  
  .file-list-item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 20px;
    background: none;
    border: none;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.2s ease;
    color: #343a40;
  }
  
  .file-list-item:hover {
    background-color: #f8f9fa;
  }
  
  .file-list-item:active {
    background-color: #e9ecef;
  }
  
  .file-list-item-name {
    flex: 1;
    font-size: 14px;
    font-weight: 500;
  }
  
  .file-list-item i {
    color: #6c757d;
    font-size: 12px;
  }
  
  /* ダークモード対応 */
  @media (prefers-color-scheme: dark) {
    .file-list-dialog {
      background: #2d3748;
    }
    
    .file-list-header {
      border-bottom-color: #4a5568;
    }
    
    .file-list-header h2 {
      color: #e2e8f0;
    }
    
    .file-list-close-button {
      color: #a0aec0;
    }
    
    .file-list-close-button:hover {
      background-color: #4a5568;
      color: #e2e8f0;
    }
    
    .file-list-loading,
    .file-list-empty {
      color: #a0aec0;
    }
    
    .file-list-error {
      color: #fc8181;
    }
    
    .file-list-item {
      color: #e2e8f0;
    }
    
    .file-list-item:hover {
      background-color: #4a5568;
    }
    
    .file-list-item:active {
      background-color: #718096;
    }
    
    .file-list-item i {
      color: #a0aec0;
    }
  }
</style>