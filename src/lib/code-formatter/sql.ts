/**
 * SQL 整形機能を提供するモジュール
 */

import NodeSQLParser from 'node-sql-parser';
const { Parser } = NodeSQLParser;

/**
 * SQL クエリを整形する
 * @param sqlText 整形対象の SQL テキスト
 * @returns 整形された SQL テキスト
 */
export function formatSQL(sqlText: string): string {
  if (!sqlText || sqlText.trim().length === 0) {
    return sqlText;
  }

  try {
    const parser = new Parser();
    
    // SQL を AST に変換
    const ast = parser.astify(sqlText.trim(), { database: 'MySQL' });
    
    // AST を整形された SQL に変換
    const formattedSQL = parser.sqlify(ast, { database: 'MySQL' });
    
    return formattedSQL;
  } catch (error) {
    // パースに失敗した場合は、基本的な整形を適用
    return basicSQLFormat(sqlText);
  }
}

/**
 * 基本的な SQL 整形（パースに失敗した場合のフォールバック）
 * @param sqlText 整形対象の SQL テキスト
 * @returns 基本的に整形された SQL テキスト
 */
function basicSQLFormat(sqlText: string): string {
  return sqlText
    .trim()
    // 複数の空白を単一スペースに変換
    .replace(/\s+/g, ' ')
    // 主要キーワードの前で改行
    .replace(/(SELECT|FROM|WHERE|JOIN|INNER JOIN|LEFT JOIN|RIGHT JOIN|GROUP BY|ORDER BY|HAVING|UNION|INSERT|UPDATE|DELETE|CREATE|DROP|ALTER)/gi, '\n$1')
    // カンマの後にスペース
    .replace(/,\s*/g, ', ')
    // 演算子の前後にスペース
    .replace(/\s*([=<>!]+)\s*/g, ' $1 ')
    // AND/OR の前後に改行とインデント
    .replace(/\s+(AND|OR)\s+/gi, '\n    $1 ')
    // 先頭の改行を削除
    .replace(/^\n/, '')
    // 各行をトリム
    .split('\n')
    .map(line => line.trim())
    .join('\n');
}

