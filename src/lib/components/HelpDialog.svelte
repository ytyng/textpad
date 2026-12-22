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
            Help
          </h2>
          <button
            class="text-neutral-500 hover:text-neutral-700 dark:text-neutral-400 dark:hover:text-neutral-200"
            on:click={handleClose}
            title="Close"
          >
            <i class="bi bi-x-lg text-xl"></i>
          </button>
        </div>

        <div class="space-y-4 text-sm text-neutral-700 dark:text-neutral-300">
          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-keyboard mr-1"></i>
              Keyboard Shortcuts
            </h3>
            <div class="space-y-2">
              <div class="flex justify-between">
                <span>New File</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⌘ + N</kbd>
              </div>
              <div class="flex justify-between">
                <span>Copy to Clipboard</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⇧ + ⌘ + C</kbd>
              </div>
              <div class="flex justify-between">
                <span>Ask AI</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⌘ + Enter</kbd>
              </div>
              <div class="flex justify-between">
                <span>Manual Completion</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">⌥ + Enter</kbd>
              </div>
              <div class="flex justify-between">
                <span>Accept Suggestion</span>
                <kbd class="px-2 py-1 text-xs bg-neutral-100 dark:bg-neutral-700 rounded">Tab</kbd>
              </div>
            </div>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-mic mr-1"></i>
              Voice Input
            </h3>
            <p class="text-xs leading-relaxed">
              Use the voice input button in the toolbar to convert speech to text.
              Microphone and speech recognition permissions are required on first use.
            </p>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-robot mr-1"></i>
              AI Features
            </h3>
            <p class="text-xs leading-relaxed">
              Press ⌘ + Enter to ask AI about your content.
              Auto-completion can be enabled/disabled in settings.
            </p>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-spellcheck mr-1"></i>
              Spell Check
            </h3>
            <p class="text-xs leading-relaxed">
              Misspelled English words are underlined in Markdown and plain text files.
              Right-click an underlined word for suggestions or to ignore it.
              Turn it on or off with the Spell button in the toolbar.
            </p>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-folder mr-1"></i>
              File Management
            </h3>
            <p class="text-xs leading-relaxed">
              Files are automatically saved to <code class="px-1 bg-neutral-100 dark:bg-neutral-700 rounded">~/.config/textpad/</code>.
              Use the leftmost toolbar button to open the Files sidebar. Select a saved file to edit it or choose Scratchpad to return to your draft.
            </p>
          </section>

          <section>
            <h3 class="font-medium text-neutral-900 dark:text-neutral-100 mb-2">
              <i class="bi bi-gear mr-1"></i>
              Configuration
            </h3>
            <p class="text-xs leading-relaxed mb-2">
              To use AI features, add settings to <code class="px-1 bg-neutral-100 dark:bg-neutral-700 rounded">~/.config/textpad/config.yaml</code>:
            </p>
            <div class="bg-neutral-50 dark:bg-neutral-700 p-2 rounded text-xs">
              <pre class="text-neutral-800 dark:text-neutral-200">anthropic_api_key: "your-api-key"
google_gemini_api_key: "your-gemini-key"
d_ytyng_api_token: "memento-token"
auto_completion_enabled: true
show_invisibles: true</pre>
            </div>
            <p class="text-xs text-neutral-500 dark:text-neutral-400 mt-1">
              * Get API keys from <a href="#" class="text-blue-500 hover:underline">Google AI Studio</a> or <a href="#" class="text-blue-500 hover:underline">Anthropic Console</a>
            </p>
          </section>
        </div>

        <div class="mt-6 flex justify-end">
          <button
            class="px-4 py-2 bg-blue-500 text-white rounded hover:bg-blue-600 transition-colors"
            on:click={handleClose}
          >
            Close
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
