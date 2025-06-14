<script lang="ts">
  import { onMount } from 'svelte';
  import { createEventDispatcher } from 'svelte';
  import ace from 'ace-builds';
  
  // ACE のワーカーとテーマを設定
  import 'ace-builds/src-noconflict/mode-markdown';
  import 'ace-builds/src-noconflict/theme-textmate';
  import 'ace-builds/src-noconflict/ext-language_tools';
  
  export let value: string = '';
  export let readonly: boolean = false;
  
  const dispatch = createEventDispatcher<{
    change: { value: string };
  }>();
  
  let container: HTMLDivElement;
  let editor: ace.Ace.Editor;
  
  onMount(() => {
    // ACE エディターを初期化
    editor = ace.edit(container);
    
    // エディターの設定
    editor.setTheme('ace/theme/textmate');
    editor.session.setMode('ace/mode/markdown');
    editor.setOptions({
      enableBasicAutocompletion: true,
      enableSnippets: true,
      enableLiveAutocompletion: true,
      fontSize: 14,
      fontFamily: 'Monaco, Menlo, Ubuntu Mono, monospace',
      showPrintMargin: false,
      wrap: true,
      readOnly: readonly
    });
    
    // 初期値を設定
    editor.setValue(value, -1);
    
    // 内容が変更されたときのイベントリスナー
    editor.on('change', () => {
      const newValue = editor.getValue();
      if (newValue !== value) {
        value = newValue;
        dispatch('change', { value: newValue });
      }
    });
    
    // クリーンアップ
    return () => {
      if (editor) {
        editor.destroy();
      }
    };
  });
  
  // 外部から値が変更されたときの処理
  $: if (editor && value !== editor.getValue()) {
    const cursorPosition = editor.getCursorPosition();
    editor.setValue(value, -1);
    editor.moveCursorToPosition(cursorPosition);
  }
  
  // フォーカスメソッドを外部に公開
  export function focus() {
    if (editor) {
      editor.focus();
    }
  }
  
  export function getEditor() {
    return editor;
  }
</script>

<div
  bind:this={container}
  class="ace-editor-container"
></div>

<style>
  .ace-editor-container {
    width: 100%;
    height: 100%;
    min-height: 400px;
  }
</style>