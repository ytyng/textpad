import { writable } from 'svelte/store';

// スナックバーの状態管理
export interface SnackbarState {
  show: boolean;
  message: string;
  actionText?: string;
  actionHandler?: () => void;
}

export const snackbarStore = writable<SnackbarState>({
  show: false,
  message: '',
});

// エディターの内容
export const editorContentStore = writable<string>('');

// 現在のファイル名
export const currentFileStore = writable<string>('current.md');

// スナックバーを表示する関数
export function showSnackbar(
  message: string,
  actionText?: string,
  actionHandler?: () => void
) {
  snackbarStore.set({
    show: true,
    message,
    actionText,
    actionHandler,
  });
}

// スナックバーを閉じる関数
export function hideSnackbar() {
  snackbarStore.update(state => ({
    ...state,
    show: false,
  }));
}