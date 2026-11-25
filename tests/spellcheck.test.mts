// スペルチェックの語の切り出しと判定のテスト (CYBERNEURA-DEV-1369)。
// 実行: pnpm test
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import {
  MAX_CHECKED_LINE_LENGTH,
  fencedCodeRows,
  findMisspellings as findInRows,
  isStillMisspelledWord,
  isCheckableWord,
  maskNonProse,
  misspellingAt,
  wordsInLine
} from '../src/lib/utils/spellcheck.ts';

const words = (line: string) => wordsInLine(line).map((w) => w.word);

type FindOptions = NonNullable<Parameters<typeof findInRows>[3]>;
const findMisspellings = (lines: string[], isCorrect: (w: string) => boolean, options: FindOptions = {}) =>
  findInRows((row) => lines[row], lines.length, isCorrect, options);

test('文章の語を位置付きで切り出す', () => {
  assert.deepEqual(wordsInLine('Helo wrld'), [
    { start: 0, end: 4, word: 'Helo' },
    { start: 5, end: 9, word: 'wrld' }
  ]);
});

test('日本語に隣接したラテン文字の語も切り出す', () => {
  assert.deepEqual(wordsInLine('これは recieve のテスト、wrongワード'), [
    { start: 4, end: 11, word: 'recieve' },
    { start: 17, end: 22, word: 'wrong' }
  ]);
});

test('アポストロフィを含む語は 1 語', () => {
  assert.deepEqual(words("don't it’s"), ["don't", 'it’s']);
});

test('略語・識別子・数字入りは検査しない', () => {
  assert.deepEqual(words('API macOS camelCase snake_case word2 x'), []);
  assert.equal(isCheckableWord('Hello'), true);
});

test('URL・パス・メール・フラグ・key=value は検査しない', () => {
  assert.deepEqual(
    words('see https://exmple.com/pth and src/libb usr@exmple.com --lockfle-only kee=vlue #tagg $varr'),
    ['see', 'and']
  );
});

test('ピリオドで直結した語 (ファイル名・e.g.) は検査しない', () => {
  assert.deepEqual(words('open confg.yaml e.g. now.'), ['open', 'now']);
});

test('ハイフンでつないだ語は別々に検査する', () => {
  assert.deepEqual(words('well-knwon'), ['well', 'knwon']);
});

test('インラインコード・リンク先・HTML タグは列を保って隠す', () => {
  const line = 'use `teh cmd` and [lnk](htp-target) <dvi class="x"> end';
  assert.equal(maskNonProse(line).length, line.length);
  assert.deepEqual(words(line), ['use', 'and', 'lnk', 'end']);
  assert.equal(wordsInLine(line).at(-1)?.start, line.indexOf('end'));
});

test('バッククォート 2 つ以上のインラインコードと、閉じていないバッククォート', () => {
  assert.deepEqual(words('aa ``teh ` cmd`` bb `cc` dd'), ['aa', 'bb', 'dd']);
  // 閉じが無いバッククォートはコードにしない
  assert.deepEqual(words('aa `bb cc'), ['aa', 'bb', 'cc']);
  // 閉じの無い `` は飛ばし、次の ` が次の ` と組になる
  assert.deepEqual(words('aa ``bb` cc `dd` ee'), ['aa', 'bb', 'dd', 'ee']);
});

test('リンク先は括弧の入れ子を数え、閉じていなくても空白までは隠す', () => {
  assert.deepEqual(words('[lnk](htp-x.test-a_(b)recieve) aft'), ['lnk', 'aft']);
  assert.deepEqual(words('[lnk](recieve aft'), ['lnk', 'aft']);
  assert.deepEqual(words('[lnk](urll "titl") aft'), ['lnk', 'titl', 'aft']);
});

test('長い行でも時間が掛からず、上限を超える行は検査しない', () => {
  const started = Date.now();
  assert.equal(maskNonProse('](a'.repeat(30000)).length, 90000);
  assert.equal(maskNonProse('`` ` '.repeat(20000)).length, 100000);
  assert.ok(Date.now() - started < 1000);
  assert.deepEqual(words('wrld '.repeat(MAX_CHECKED_LINE_LENGTH / 5 + 1)), []);
});

test('引用の中のコードブロック', () => {
  assert.deepEqual(fencedCodeRows(['> ```sh', '> cod', '> ```', 'after']), [true, true, true, false]);
  // 閉じが無くても、引用を抜ければ囲みは終わる。抜けた行が新しい囲みを開くこともある
  assert.deepEqual(fencedCodeRows(['> ```', '> cod', '', 'prose', '> x']), [true, true, false, false, false]);
  assert.deepEqual(fencedCodeRows(['> > ```', '> > cod', '> still', '```', 'cod']), [true, true, false, true, true]);
  // 引用の外の囲みは、空行では終わらない
  assert.deepEqual(fencedCodeRows(['```', '', '> q', '```', 'x']), [true, true, true, true, false]);
  // リスト項目の中の囲み。字下げした閉じで閉じ、後ろの文章は検査の対象に戻る
  assert.deepEqual(fencedCodeRows(['- ```', '  cod', '  ```', '', 'prose']), [true, true, true, false, false]);
  assert.deepEqual(fencedCodeRows(['1. item', '    - ```sh', '      cod', '      ```', 'x']), [false, true, true, true, false]);
  // 囲みの中のリスト記号付きの行は閉じではない
  assert.deepEqual(fencedCodeRows(['```', '- ```', '```', 'x']), [true, true, true, false]);
  // 1 行のインラインコードは囲みを開かない
  assert.deepEqual(fencedCodeRows(['```code``` text', 'x']), [false, false]);
  // 後ろに文字がある囲みでは閉じない
  assert.deepEqual(fencedCodeRows(['```', '``` js', '```', 'x']), [true, true, true, false]);
});

test('下線の位置に今もその語が 1 語としてあるか', () => {
  const m = { row: 0, start: 2, end: 6, word: 'worl' };
  assert.equal(isStillMisspelledWord('a worl b', m), true);
  assert.equal(isStillMisspelledWord('a worl', m), true);
  assert.equal(isStillMisspelledWord('a world b', m), false);
  assert.equal(isStillMisspelledWord('aaworl b', m), false);
  assert.equal(isStillMisspelledWord("a worl's", m), false);
  assert.equal(isStillMisspelledWord('a work b', m), false);
  // 日本語は語の続きではない
  assert.equal(isStillMisspelledWord('あ worlを', m), true);
});

test('コードブロックの行を判定する', () => {
  assert.deepEqual(
    fencedCodeRows(['text', '```js', 'cod', '~~~', '```', 'after', '~~~~', '```', '~~~', '~~~~', 'x']),
    [false, true, true, true, true, false, true, true, true, true, false]
  );
  // 閉じていない囲みは末尾まで
  assert.deepEqual(fencedCodeRows(['```', 'a']), [true, true]);
});

const dict = new Set(['hello', 'world', "don't"]);
const isCorrect = (w: string) => dict.has(w.toLowerCase());

test('誤りだけを集める', () => {
  assert.deepEqual(findMisspellings(['Hello wrld', 'world'], isCorrect), [
    { row: 0, start: 6, end: 10, word: 'wrld' }
  ]);
});

test('曲線のアポストロフィは直線に揃えて引く', () => {
  assert.deepEqual(findMisspellings(['don’t'], isCorrect), []);
});

test('行の範囲・コードブロック・無視する語', () => {
  const lines = ['aaa', '```', 'bbb', '```', 'ccc Ddd'];
  assert.deepEqual(
    findMisspellings(lines, isCorrect, { firstRow: 1, lastRow: 99, fenced: fencedCodeRows(lines) }).map((m) => m.word),
    ['ccc', 'Ddd']
  );
  assert.deepEqual(
    findMisspellings(lines, isCorrect, { fenced: null, ignored: new Set(['ddd', 'aaa']) }).map(
      (m) => m.word
    ),
    ['bbb', 'ccc']
  );
  assert.deepEqual(findMisspellings(lines, isCorrect, { firstRow: 2, lastRow: 2, fenced: fencedCodeRows(lines) }), []);
});

test('位置から誤りを引く', () => {
  const found = findMisspellings(['Hello wrld'], isCorrect);
  assert.equal(misspellingAt(found, 0, 6)?.word, 'wrld');
  assert.equal(misspellingAt(found, 0, 10)?.word, 'wrld');
  assert.equal(misspellingAt(found, 0, 5), null);
  assert.equal(misspellingAt(found, 1, 7), null);
});

test('同梱の英語辞書で判定できる', () => {
  // 画面と同じ nspell + dictionary-en を Node から読む
  const require = createRequire(import.meta.url);
  const nspell = require('nspell');
  const dir = new URL('../node_modules/dictionary-en/', import.meta.url);
  const spell = nspell(readFileSync(new URL('index.aff', dir), 'utf8'), readFileSync(new URL('index.dic', dir), 'utf8'));
  const found = findMisspellings(
    ["I recieve teh message. It's John's well-known color, colour and naïve café."],
    (w) => spell.correct(w)
  );
  // 辞書は米国英語なので colour は誤り扱い。アクセント付きの語は検査しない
  assert.deepEqual(found.map((m) => m.word), ['recieve', 'teh', 'colour']);
  assert.ok(spell.suggest('recieve').includes('receive'));
});
