// スペルチェックの対象語の切り出しと判定 (CYBERNEURA-DEV-1369)。
// エディタ (ACE) にも辞書にも依存しない純関数だけを置く。テストは tests/spellcheck.test.mts。

/// 綴りの誤りと判定した語の位置。end は語の直後の列 (排他的)
export interface Misspelling {
  row: number;
  start: number;
  end: number;
  word: string;
}

export interface CheckOptions {
  /// 検査する行の範囲 (両端を含む)。省略時は全行
  firstRow?: number;
  lastRow?: number;
  /// 各行が Markdown のコードブロックの中か (fencedCodeRows の結果)。中の行は検査しない。
  /// 先頭から数えないと決まらないので、呼ぶ側が本文の変更時にだけ作り直して使い回す
  fenced?: readonly boolean[] | null;
  /// 利用者が無視すると決めた語 (小文字)
  ignored?: ReadonlySet<string>;
}

/// これより長い行は文章ではない (minify されたデータ等) とみなして検査しない。
/// 入力のたびに画面内の行を引き直すので、1 行の処理時間に上限を置く意味もある
export const MAX_CHECKED_LINE_LENGTH = 5000;

/// これより長い語には置き換え候補を出さない。辞書の候補探索は語の長さに対して急に遅くなり
/// (500 文字で数秒)、同期処理なので画面が止まる
export const MAX_SUGGESTED_WORD_LENGTH = 30;

/// スペルチェックを掛ける ACE のモード。ソースコードは識別子だらけで誤検出しかしないので対象外
export const SPELLCHECK_MODES: ReadonlySet<string> = new Set(['markdown', 'text']);

// ラテン文字の語。日本語等に隣接していても、ラテン文字の部分だけを 1 語として切り出す。
// 数字と _ は「語ではない」の判定に使うため、ここでは語の一部として拾っておく
const WORD_RE = /[A-Za-zÀ-ɏ0-9_]+(?:['’][A-Za-zÀ-ɏ]+)*/g;

const CHUNK_RE = /\S+/g;

// 空白区切りのかたまりのうち、文章ではないもの:
// URL・パス・メールアドレス・key=value・CLI のフラグ・ハッシュタグ・メンション・変数
const NON_PROSE_CHUNK_RE = /[\/\\@=]|^[-#$%&]+[A-Za-z0-9]/;

const HTML_TAG_RE = /<[^<>]+>/g;
// コードブロックの囲み。引用 (>) やリスト項目 (- / 1.) の中のものも拾う。
// 入れ子のリストでは字下げが深くなるので、字下げの幅は問わない (開きと閉じを同じ基準で拾うことを優先)。
// [1] = 囲みの前のリスト記号、[2] = 囲み、[3] = 囲みの後ろの文字
const FENCE_RE = /^\s*(?:>\s*)*((?:(?:[-*+]|\d{1,9}[.)])\s+)*)(`{3,}|~{3,})\s*(.*)$/;
const WORD_CHAR_RE = /[A-Za-z\u00C0-\u024F0-9_]/;

/// chars の [from, to) を空白にする
function blankRange(chars: string[], from: number, to: number) {
  for (let i = from; i < to; i++) chars[i] = ' ';
}

// インラインコード。開きと同じ個数のバッククォートで閉じる (`a` も ``a ` b`` も)。
// 正規表現の後方参照だと、閉じていない行で同じ範囲を何度も走査するので手で 1 回だけ走査する
function maskInlineCode(line: string, chars: string[]) {
  // 連続したバッククォートのかたまりを先に全部拾う
  const runs: { start: number; length: number }[] = [];
  for (let i = 0; i < line.length; ) {
    if (line[i] !== '`') {
      i++;
      continue;
    }
    let end = i;
    while (end < line.length && line[end] === '`') end++;
    runs.push({ start: i, length: end - i });
    i = end;
  }
  // 長さごとに「まだ後ろにある」かたまりを引けるよう、後ろから数えておく
  const remaining = new Map<number, number>();
  for (const run of runs) remaining.set(run.length, (remaining.get(run.length) ?? 0) + 1);
  for (let r = 0; r < runs.length; r++) {
    const open = runs[r];
    remaining.set(open.length, (remaining.get(open.length) ?? 0) - 1);
    // 同じ長さの閉じが後ろに無ければ、探しに行かない (走査を全体で 1 回に抑える)
    if ((remaining.get(open.length) ?? 0) <= 0) continue;
    let c = r + 1;
    while (runs[c].length !== open.length) {
      remaining.set(runs[c].length, (remaining.get(runs[c].length) ?? 0) - 1);
      c++;
    }
    remaining.set(open.length, (remaining.get(open.length) ?? 0) - 1);
    blankRange(chars, open.start, runs[c].start + runs[c].length);
    r = c;
  }
}

// Markdown のリンク先 ](...)。括弧の入れ子 (a_(b)) を数え、空白か行末で打ち切る。
// 閉じ括弧が無いリンク先も空白までは URL なので隠す
function maskLinkTargets(line: string, chars: string[]) {
  let from = 0;
  for (;;) {
    const open = line.indexOf('](', from);
    if (open < 0) return;
    let depth = 1;
    let i = open + 2;
    for (; i < line.length && depth > 0; i++) {
      const ch = line[i];
      if (ch === '(') depth++;
      else if (ch === ')') depth--;
      else if (/\s/.test(ch)) break;
    }
    blankRange(chars, open + 1, i);
    // 走査した所から先だけを見るので、行全体で 1 回の走査になる
    from = i;
  }
}

/// 検査しない部分を、列の位置を保ったまま空白に置き換える
export function maskNonProse(line: string): string {
  const chars = Array.from({ length: line.length }, (_, i) => line[i]);
  maskInlineCode(line, chars);
  // リンク先は元の行で探す (インラインコードの中の ]( は既に空白になっていて害が無い)
  maskLinkTargets(line, chars);
  return chars.join('').replace(HTML_TAG_RE, (match) => ' '.repeat(match.length));
}

/// 辞書を引く価値のある語か。略語・識別子・型番は辞書に無くて当然なので検査しない
export function isCheckableWord(word: string): boolean {
  if (word.length < 2) return false;
  if (/[0-9_]/.test(word)) return false;
  // 同梱の辞書は英語 (米国) だけ。アクセント付きの語 (café, naïve, 他言語) は判定できない
  if (/[^A-Za-z'\u2019]/.test(word)) return false;
  // 全部大文字 (API, HTTP) と、2 文字目以降に大文字がある語 (camelCase, macOS, iPhone)
  if (/[A-ZÀ-Þ]/.test(word.slice(1))) return false;
  return true;
}

/// 1 行の中の検査対象の語と、その位置
export function wordsInLine(line: string): { start: number; end: number; word: string }[] {
  if (line.length > MAX_CHECKED_LINE_LENGTH) return [];
  const masked = maskNonProse(line);
  const words: { start: number; end: number; word: string }[] = [];
  for (const chunk of masked.matchAll(CHUNK_RE)) {
    const chunkText = chunk[0];
    if (NON_PROSE_CHUNK_RE.test(chunkText)) continue;
    const chunkStart = chunk.index ?? 0;
    for (const m of chunkText.matchAll(WORD_RE)) {
      const word = m[0];
      const index = m.index ?? 0;
      if (!isCheckableWord(word)) continue;
      // file.ext や e.g. のように、ピリオドで別の文字へ直結している語は文章の語ではない
      const before = chunkText.slice(Math.max(0, index - 2), index);
      const after = chunkText.slice(index + word.length, index + word.length + 2);
      if (/[A-Za-z0-9]\.$/.test(before) || /^\.[A-Za-z0-9]/.test(after)) continue;
      words.push({ start: chunkStart + index, end: chunkStart + index + word.length, word });
    }
  }
  return words;
}

/// 行頭の引用記号 (>) の個数
function quoteDepth(line: string): number {
  const prefix = /^\s*((?:>\s*)*)/.exec(line)?.[1] ?? '';
  return prefix.replace(/[^>]/g, '').length;
}

/// 各行が Markdown のコードブロックの中 (囲みの行自身を含む) かどうか
export function fencedCodeRows(lines: readonly string[]): boolean[] {
  const result: boolean[] = [];
  let fence: string | null = null;
  // 囲みを開いた行の引用 (>) の深さ。引用の中の囲みは、閉じが無くても引用が終われば終わる
  let fenceQuoteDepth = 0;
  for (const line of lines) {
    if (fence !== null && fenceQuoteDepth > 0 && quoteDepth(line) < fenceQuoteDepth) {
      // 引用を抜けた。この行は囲みの外として、下で改めて判定する
      fence = null;
    }
    const m = FENCE_RE.exec(line);
    if (fence === null) {
      // ``` の後ろにバッククォートがある行 (```code``` のようなインラインコード) は囲みではない
      if (m && !(m[2][0] === '`' && m[3].includes('`'))) {
        fence = m[2];
        fenceQuoteDepth = quoteDepth(line);
        result.push(true);
      } else {
        result.push(false);
      }
      continue;
    }
    result.push(true);
    // 閉じるのは、開いた時と同じ記号で同じ長さ以上の、後ろに何も書かれていない囲みだけ。
    // リスト記号の付いた行 (- ```) は囲みの中身であって、閉じではない
    if (m && m[1] === '' && m[2][0] === fence[0] && m[2].length >= fence.length && m[3] === '') {
      fence = null;
    }
  }
  return result;
}

/// 辞書は直線の ' しか知らないので、曲線の ’ を揃えてから引く
export function normalizeWord(word: string): string {
  return word.replace(/’/g, "'");
}

/// 指定範囲の行から、綴りの誤りを集める。isCorrect は辞書の判定。
/// 本文は行の配列ではなく getLine で受ける (大きなファイルで、見えている行だけを読むため)
export function findMisspellings(
  getLine: (row: number) => string,
  rowCount: number,
  isCorrect: (word: string) => boolean,
  options: CheckOptions = {}
): Misspelling[] {
  const firstRow = Math.max(0, options.firstRow ?? 0);
  const lastRow = Math.min(rowCount - 1, options.lastRow ?? rowCount - 1);
  const result: Misspelling[] = [];
  for (let row = firstRow; row <= lastRow; row++) {
    if (options.fenced?.[row]) continue;
    for (const { start, end, word } of wordsInLine(getLine(row))) {
      const normalized = normalizeWord(word);
      if (options.ignored?.has(normalized.toLowerCase())) continue;
      if (isCorrect(normalized)) continue;
      result.push({ row, start, end, word });
    }
  }
  return result;
}

/// (row, column) にある誤りを返す。語の直後 (column === end) も含める
export function misspellingAt(
  misspellings: readonly Misspelling[],
  row: number,
  column: number
): Misspelling | null {
  return (
    misspellings.find((m) => m.row === row && m.start <= column && column <= m.end) ?? null
  );
}

/// 行の m の位置に、今も m.word が「1 語として」あるか。
/// 下線は入力に少し遅れて追従するので、候補メニューを出す時と置き換える時に確かめる。
/// 文字の一致だけだと、worl に d を足した直後の world の先頭 4 文字にも一致してしまう
export function isStillMisspelledWord(line: string, m: Misspelling): boolean {
  if (line.slice(m.start, m.end) !== m.word) return false;
  const before = m.start > 0 ? line[m.start - 1] : '';
  const after = line[m.end] ?? '';
  return !WORD_CHAR_RE.test(before) && !WORD_CHAR_RE.test(after) && !/['\u2019]/.test(after + before);
}
