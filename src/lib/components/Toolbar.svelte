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
  <h1 class="toolbar-title">
    <i class="bi bi-file-text"></i>
    TextPad
  </h1>
  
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
    justify-content: space-between;
    padding: 8px 16px;
    background-color: #f8f9fa;
    border-bottom: 1px solid #e9ecef;
    height: 48px;
    flex-shrink: 0;
  }
  
  .toolbar-title {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    color: #343a40;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  
  .toolbar-actions {
    display: flex;
    gap: 4px;
  }
  
  .toolbar-button {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 12px;
    background: none;
    border: 1px solid transparent;
    border-radius: 6px;
    cursor: pointer;
    font-size: 14px;
    color: #495057;
    transition: all 0.2s ease;
  }
  
  .toolbar-button:hover {
    background-color: #e9ecef;
    border-color: #dee2e6;
  }
  
  .toolbar-button:active {
    background-color: #dee2e6;
    transform: translateY(1px);
  }
  
  .toolbar-button i {
    font-size: 16px;
  }
  
  .toolbar-button-text {
    font-weight: 500;
  }
  
  @media (max-width: 640px) {
    .toolbar-button-text {
      display: none;
    }
    
    .toolbar-button {
      padding: 6px 8px;
    }
  }
  
  /* ダークモード対応 */
  @media (prefers-color-scheme: dark) {
    .toolbar {
      background-color: #2d3748;
      border-bottom-color: #4a5568;
    }
    
    .toolbar-title {
      color: #e2e8f0;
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