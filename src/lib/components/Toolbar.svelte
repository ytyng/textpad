<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  
  const dispatch = createEventDispatcher<{
    newFile: void;
    openFileList: void;
    copyToClipboard: void;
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
</script>

<div class="toolbar">
  <div class="toolbar-actions">
    <button
      class="toolbar-button"
      on:click={handleNewFile}
      title="新規作成 (Cmd+N)"
    >
      <i class="bi bi-file-plus"></i>
      <span class="toolbar-button-text">新規</span>
    </button>
    
    <button
      class="toolbar-button"
      on:click={handleOpenFileList}
      title="ファイル一覧"
    >
      <i class="bi bi-list-ul"></i>
      <span class="toolbar-button-text">一覧</span>
    </button>
    
    <button
      class="toolbar-button"
      on:click={handleCopyToClipboard}
      title="クリップボードにコピー (Shift+Cmd+C)"
    >
      <i class="bi bi-clipboard"></i>
      <span class="toolbar-button-text">コピー</span>
    </button>
  </div>
</div>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    padding: 4px 8px;
    background-color: #f5f5f5;
    border-bottom: 1px solid #e0e0e0;
    height: 36px;
    flex-shrink: 0;
  }
  
  
  .toolbar-actions {
    display: flex;
    gap: 4px;
  }
  
  .toolbar-button {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 10px;
    background: none;
    border: 1px solid transparent;
    border-radius: 4px;
    cursor: pointer;
    font-size: 13px;
    color: #495057;
    transition: all 0.2s ease;
  }
  
  .toolbar-button:hover {
    background-color: #e8e8e8;
    border-color: #d0d0d0;
  }
  
  .toolbar-button:active {
    background-color: #d8d8d8;
    transform: translateY(1px);
  }
  
  .toolbar-button i {
    font-size: 14px;
  }
  
  .toolbar-button-text {
    font-weight: 400;
  }
  
  @media (max-width: 640px) {
    .toolbar-button-text {
      display: none;
    }
    
    .toolbar-button {
      padding: 4px 6px;
    }
  }
  
  /* ダークモード対応 */
  @media (prefers-color-scheme: dark) {
    .toolbar {
      background-color: #2d3748;
      border-bottom-color: #4a5568;
    }
    
    
    .toolbar-button {
      color: #cbd5e0;
    }
    
    .toolbar-button:hover {
      background-color: #4a5568;
      border-color: #718096;
    }
    
    .toolbar-button:active {
      background-color: #718096;
    }
  }
</style>