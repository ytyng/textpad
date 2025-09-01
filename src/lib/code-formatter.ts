/**
 * コード形式の自動判定と整形機能を提供するモジュール
 */

/**
 * サポートされているコード形式
 */
export enum CodeFormat {
  SQL = 'sql',
  UNKNOWN = 'unknown'
}

/**
 * SQL キーワードのリスト（大文字小文字問わず判定）
 */
const SQL_KEYWORDS = [
  'SELECT', 'INSERT', 'UPDATE', 'DELETE', 'CREATE', 'DROP', 'ALTER',
  'FROM', 'WHERE', 'JOIN', 'INNER', 'LEFT', 'RIGHT', 'FULL', 'OUTER',
  'GROUP', 'ORDER', 'HAVING', 'UNION', 'WITH', 'AS', 'ON', 'INTO',
  'VALUES', 'SET', 'TABLE', 'DATABASE', 'INDEX', 'VIEW', 'TRIGGER'
];

/**
 * テキストからコード形式を自動判定する
 * @param text 判定対象のテキスト
 * @returns 判定されたコード形式
 */
export function detectCodeFormat(text: string): CodeFormat {
  if (!text || text.trim().length === 0) {
    return CodeFormat.UNKNOWN;
  }

  // SQL の判定: SQL キーワードが2つ以上含まれていれば SQL とみなす
  const upperCaseText = text.toUpperCase();
  const keywordMatches = SQL_KEYWORDS.filter(keyword => 
    upperCaseText.includes(keyword)
  );

  if (keywordMatches.length >= 2) {
    return CodeFormat.SQL;
  }

  return CodeFormat.UNKNOWN;
}

/**
 * コードを整形する
 * @param text 整形対象のテキスト
 * @param format 指定されたコード形式（省略時は自動判定）
 * @returns 整形されたテキスト
 */
export async function formatCode(text: string, format?: CodeFormat): Promise<string> {
  const detectedFormat = format || detectCodeFormat(text);

  switch (detectedFormat) {
    case CodeFormat.SQL:
      const { formatSQL } = await import('./code-formatter/sql');
      return formatSQL(text);
    
    case CodeFormat.UNKNOWN:
    default:
      // 未対応の形式の場合は元のテキストをそのまま返す
      return text;
  }
}