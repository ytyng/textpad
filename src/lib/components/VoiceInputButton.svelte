<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  
  export let isRecording = false;
  export let disabled = false;
  
  const dispatch = createEventDispatcher<{
    start: void;
    stop: void;
    toggle: void;
  }>();
  
  function handleClick() {
    if (isRecording) {
      dispatch('stop');
    } else {
      dispatch('start');
    }
    dispatch('toggle');
  }
</script>

<button
  on:click={handleClick}
  {disabled}
  class="flex items-center justify-center w-8 h-8 rounded-md transition-all duration-200
         {isRecording 
           ? 'bg-red-500 hover:bg-red-600 text-white animate-pulse' 
           : 'bg-neutral-700 hover:bg-neutral-600 text-neutral-300 hover:text-white'}"
  title={isRecording ? '音声入力を停止' : '音声入力を開始'}
  aria-label={isRecording ? '音声入力を停止' : '音声入力を開始'}
  data-annotate="button-voice-input"
>
  <i class="bi {isRecording ? 'bi-mic-fill' : 'bi-mic-mute-fill'} text-base"></i>
</button>