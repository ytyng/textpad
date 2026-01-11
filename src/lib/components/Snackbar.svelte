<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  
  export let message: string = '';
  export let show: boolean = false;
  export let duration: number = 10000; // 10秒後に自動で消える
  export let actionText: string = '';
  export let actionHandler: (() => void) | null = null;
  
  const dispatch = createEventDispatcher<{
    close: void;
    action: void;
  }>();
  
  let timeoutId: number | null = null;
  
  // show が true になったときにタイマーを開始
  $: if (show && duration > 0) {
    if (timeoutId) {
      clearTimeout(timeoutId);
    }
    timeoutId = setTimeout(() => {
      show = false;
      dispatch('close');
    }, duration);
  }
  
  function handleClose() {
    if (timeoutId) {
      clearTimeout(timeoutId);
      timeoutId = null;
    }
    show = false;
    dispatch('close');
  }
  
  function handleAction() {
    if (actionHandler) {
      actionHandler();
    }
    dispatch('action');
  }
</script>

{#if show}
  <div class="snackbar-container snackbar-enter">
    <div class="snackbar">
      <span class="snackbar-message">{message}</span>
      <div class="snackbar-actions">
        {#if actionText && actionHandler}
          <button
            class="snackbar-action-button"
            on:click={handleAction}
          >
            {actionText}
          </button>
        {/if}
        <button
          class="snackbar-close-button"
          on:click={handleClose}
          aria-label="Close"
        >
          <i class="bi bi-x"></i>
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .snackbar-container {
    position: fixed;
    bottom: 20px;
    right: 20px;
    z-index: 1000;
    max-width: 400px;
  }
  
  .snackbar {
    background-color: #323232;
    color: white;
    padding: 12px 16px;
    border-radius: 8px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 48px;
  }
  
  .snackbar-message {
    flex: 1;
    margin-right: 12px;
    font-size: 14px;
    line-height: 1.4;
  }
  
  .snackbar-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  
  .snackbar-action-button {
    background: none;
    border: none;
    color: #bb86fc;
    cursor: pointer;
    padding: 4px 8px;
    border-radius: 4px;
    font-size: 14px;
    font-weight: 500;
    text-transform: uppercase;
  }
  
  .snackbar-action-button:hover {
    background-color: rgba(187, 134, 252, 0.1);
  }
  
  .snackbar-close-button {
    background: none;
    border: none;
    color: white;
    cursor: pointer;
    padding: 4px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
  }
  
  .snackbar-close-button:hover {
    background-color: rgba(255, 255, 255, 0.1);
  }
</style>