/**
 * SQL 整形機能を提供するモジュール
 */
import { format } from 'sql-formatter';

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
    // sql-formatter を使って整形する
    // see: https://github.com/sql-formatter-org/sql-formatter
    return format(sqlText, {
      language: 'mysql',
      keywordCase: 'upper',
      indent: '  ',
      linesBetweenQueries: 2, // 複数のクエリがある場合の間の行数
    });
  } catch (error) {
    // パースに失敗した場合は、元のテキストをそのまま返す
    // ユーザーが入力中の不完全なSQLである可能性が高いため
    console.error('SQL format error:', error);
    return sqlText;
  }
}