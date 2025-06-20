import { writable } from 'svelte/store';
import type ace from 'ace-builds';

// ACE エディターのインスタンスを保持するストア
export const editorStore = writable<ace.Ace.Editor | null>(null);

// エディターに関連する操作を提供する関数
export const editorActions = {
  // エディターの値を取得
  getValue: (): string => {
    let value = '';
    editorStore.subscribe(editor => {
      if (editor) {
        value = editor.getValue();
      }
    })();
    return value;
  },

  // カーソル位置を取得
  getCursorPosition: () => {
    let position = null;
    editorStore.subscribe(editor => {
      if (editor) {
        position = editor.getCursorPosition();
      }
    })();
    return position;
  },

  // エディターにテキストを挿入
  insertText: (text: string) => {
    editorStore.subscribe(editor => {
      if (editor) {
        const cursor = editor.getCursorPosition();
        editor.session.insert(cursor, text);
      }
    })();
  },

  // エディターにフォーカス
  focus: () => {
    editorStore.subscribe(editor => {
      if (editor) {
        editor.focus();
      }
    })();
  }
};