<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  let text = 'Loading licenses…';
  onMount(async () => {
    try { text = await invoke<string>('third_party_notices'); }
    catch (error) { text = `Could not load licenses: ${error}`; }
  });
</script>
<main class="h-screen overflow-y-auto bg-neutral-100 p-5 text-neutral-900 dark:bg-neutral-900 dark:text-neutral-100">
  <h1 class="mb-4 text-xl font-bold">Third-Party Licenses</h1>
  <pre class="whitespace-pre-wrap break-words text-xs">{text}</pre>
</main>
