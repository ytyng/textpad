<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { formatBuildTime } from '$lib/utils/built';
  let version = '';
  let built = '';
  let error = '';
  onMount(async () => {
    try {
      const info = await invoke<{ version: string; built_at: number; zone: string | null }>('get_app_info');
      const date = new Date(info.built_at * 1000);
      const zone = info.zone ?? new Intl.DateTimeFormat(undefined, { timeZoneName: 'short' }).formatToParts(date).find(p => p.type === 'timeZoneName')?.value ?? '';
      version = info.version;
      built = formatBuildTime(date, zone);
    } catch (e) { error = String(e); }
  });
</script>
<main class="flex h-screen overflow-y-auto flex-col items-center justify-center gap-3 bg-neutral-100 p-6 text-center text-neutral-900 dark:bg-neutral-900 dark:text-neutral-100">
  <h1 class="text-2xl font-bold">Textpad</h1>
  {#if version}<div><p>Version {version}</p><p class="text-sm">{built}</p></div>{/if}
  <p>A Markdown editor with AI assistance.</p>
  <p>Copyright © 2025 ytyng · MIT License</p>
  <p>github.com/ytyng/textpad</p>
  {#if error}<p role="alert">{error}</p>{/if}
</main>
