// 英語辞書 (Hunspell 形式) の読み込み (CYBERNEURA-DEV-1369)。
// 辞書は約 550KB あるので、スペルチェックが ON の時に初めて dynamic import する。

import { MAX_SUGGESTED_WORD_LENGTH } from './spellcheck';

const MAX_CACHED_WORDS = 20000;

export interface SpellChecker {
  correct(word: string): boolean;
  suggest(word: string): string[];
}

let loading: Promise<SpellChecker> | null = null;

async function load(): Promise<SpellChecker> {
  // dictionary-en の index.js は Node の fs で辞書を読むのでブラウザでは使えない。
  // package.json の exports が index.js しか公開していないため、辞書ファイルは相対パスで取り込む
  const [nspellModule, aff, dic] = await Promise.all([
    import('nspell'),
    import('../../../node_modules/dictionary-en/index.aff?raw'),
    import('../../../node_modules/dictionary-en/index.dic?raw')
  ]);
  const spell = nspellModule.default(aff.default, dic.default);
  // 同じ語を何度も引くので結果を覚えておく (入力のたびに画面内の全語を引き直すため)
  const cache = new Map<string, boolean>();
  return {
    correct(word: string): boolean {
      let known = cache.get(word);
      if (known === undefined) {
        known = spell.correct(word);
        // 長く開いたままでも太り続けないよう、溜まったら捨てて引き直す
        if (cache.size >= MAX_CACHED_WORDS) cache.clear();
        cache.set(word, known);
      }
      return known;
    },
    suggest(word: string): string[] {
      if (word.length > MAX_SUGGESTED_WORD_LENGTH) return [];
      return spell.suggest(word);
    }
  };
}

export function loadSpellChecker(): Promise<SpellChecker> {
  if (!loading) {
    loading = load().catch((error) => {
      // 失敗を覚えたままにすると、次に ON にしても二度と読み込めない
      loading = null;
      throw error;
    });
  }
  return loading;
}
