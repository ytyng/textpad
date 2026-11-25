// スペルチェックの ON / OFF と、無視する語 (CYBERNEURA-DEV-1369)。
// ツールバーのボタンで切り替える表示設定なので、config.yaml ではなく localStorage に置く。
import { writable } from 'svelte/store';

const ENABLED_KEY = 'textpad.spellCheck.enabled';
const IGNORED_KEY = 'textpad.spellCheck.ignoredWords';
/// 無視する語の上限。localStorage を際限なく太らせない
const MAX_IGNORED_WORDS = 2000;

function storage(): Storage | null {
  return typeof localStorage === 'undefined' ? null : localStorage;
}

function readEnabled(): boolean {
  // 未設定は ON
  return storage()?.getItem(ENABLED_KEY) !== 'false';
}

function readIgnored(): Set<string> {
  const raw = storage()?.getItem(IGNORED_KEY);
  if (!raw) return new Set();
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return new Set();
    return new Set(parsed.filter((w): w is string => typeof w === 'string'));
  } catch {
    // 手で壊された値は捨てる
    return new Set();
  }
}

export const spellCheckEnabled = writable<boolean>(readEnabled());

export const ignoredWords = writable<Set<string>>(readIgnored());

export function toggleSpellCheck() {
  spellCheckEnabled.update((enabled) => {
    const next = !enabled;
    storage()?.setItem(ENABLED_KEY, String(next));
    return next;
  });
}

/// 語を無視リストに足す。大小の違いは区別しない
export function ignoreWord(word: string) {
  ignoredWords.update((words) => {
    const next = new Set(words);
    next.add(word.toLowerCase());
    // 古いものから捨てる (Set は挿入順)
    while (next.size > MAX_IGNORED_WORDS) {
      next.delete(next.values().next().value as string);
    }
    storage()?.setItem(IGNORED_KEY, JSON.stringify([...next]));
    return next;
  });
}
