<script lang="ts">
  import { createEventDispatcher } from 'svelte';

  export let show = false;

  const dispatch = createEventDispatcher<{
    close: void;
  }>();

  function handleClose() {
    show = false;
    dispatch('close');
  }

  function handleBackdropClick(event: MouseEvent) {
    if (event.target === event.currentTarget) {
      handleClose();
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      handleClose();
    }
  }
</script>

{#if show}
  <!-- svelte-ignore a11y-click-events-have-key-events -->
  <!-- svelte-ignore a11y-no-static-element-interactions -->
  <div
    class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50"
    on:click={handleBackdropClick}
    on:keydown={handleKeydown}
    tabindex="-1"
  >
    <div class="bg-white dark:bg-neutral-800 rounded-lg shadow-xl max-w-md w-full mx-4 max-h-[80vh] overflow-y-auto">
      <div class="p-6">
        <div class="flex items-center justify-between mb-4">
          <h2 class="text-lg font-semibold text-neutral-900 dark:text-neutral-100">
            <i class="bi bi-question-circle mr-2"></i>
            ヘルプ
          </h2>
          <button
            class="text-neutral-500 hover:text-neutral-700 dark:text-neutral-400 dark:hover:text-neutral-200"
            on:click={handleClose}
            title="閉じる"
          >
            <i class="bi bi-x-lg text-xl"></i>
          </button>
        </div>

        <div class="space-y-4 text-sm text-neutral-700 dark:text-neutral-300">
          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-keyboard mr-1"></i>
              キーボードショートカット
            </h3>
            <div class="space-y-2">
              <div class="flex justify-between">
                <span>新規作成</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⌘ + N</kbd>
              </div>
              <div class="flex justify-between">
                <span>クリップボードにコピー</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⇧ + ⌘ + C</kbd>
              </div>
              <div class="flex justify-between">
                <span>AI に質問</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⌘ + Enter</kbd>
              </div>
              <div class="flex justify-between">
                <span>手動補完</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⌥ + Enter</kbd>
              </div>
              <div class="flex justify-between">
                <span>サジェスト採用</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">Tab</kbd>
              </div>
            </div>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-mic mr-1"></i>
              音声入力
            </h3>
            <p class="text-xs leading-relaxed">
              ツールバーの音声入力ボタンで、音声をテキストに変換できます。
              初回使用時はマイクと音声認識の許可が必要です。
            </p>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-robot mr-1"></i>
              AI 機能
            </h3>
            <p class="text-xs leading-relaxed">
              「⌘ + Enter」で入力内容を AI に質問できます。
              自動補完機能は設定で有効/無効を切り替えられます。
            </p>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-folder mr-1"></i>
              ファイル管理
            </h3>
            <p class="text-xs leading-relaxed">
              ファイルは <code class="px-1 bg-neutral-100 dark:bg-neutral-700 rounded">~/.config/textpad/</code> に自動保存されます。
              履歴ボタンから過去のファイルにアクセスできます。
            </p>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-gear mr-1"></i>
              設定ファイル
            </h3>
            <p class="text-xs leading-relaxed mb-2">
              AI 機能を使用するには、<code class="px-1 bg-neutral-100 dark:bg-neutral-700 rounded">~/.config/textpad/config.yaml</code> に設定を記載してください：
            </p>
            <div class="bg-neutral-50 dark:bg-neutral-700 p-2 rounded text-xs">
              <pre class="text-neutral-800 dark:text-neutral-200">GOOGLE_GEMINI_API_KEY: "あなたのAPIキー"
D_YTYNG_API_TOKEN: "mementoトークン"
AUTO_COMPLETION_ENABLED: true</pre>
            </div>
            <p class="text-xs text-neutral-500 dark:text-neutral-400 mt-1">
              ※ Gemini API キーは <a href="#" class="text-blue-500 hover:underline">Google AI Studio</a> で取得できます
            </p>
          </section>
        </div>

        <div class="mt-6 flex justify-end">
          <button
            class="px-4 py-2 bg-blue-500 text-white rounded hover:bg-blue-600 transition-colors"
            on:click={handleClose}
          >
            閉じる
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  kbd {
    font-family: ui-monospace, SFMono-Regular, "SF Mono", Consolas, "Liberation Mono", Menlo, monospace;
  }

  code {
    font-family: ui-monospace, SFMono-Regular, "SF Mono", Consolas, "Liberation Mono", Menlo, monospace;
  }
</style>
