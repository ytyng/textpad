/**
 * SQL 整形機能のテスト
 */

import { formatSQL } from '../sql';

/**
 * テスト用の SQL サンプル
 */
const TEST_SQL_SAMPLES = {
  simple: "select id,name from users where age > 18 and status='active' order by name",
  complex: "select u.id, u.name, p.title from users u inner join posts p on u.id = p.user_id where u.age > 18 and p.status = 'published' group by u.id having count(p.id) > 5 order by u.name limit 10",
  insert: "insert into users (name, email, age) values ('John Doe', 'john@example.com', 30)",
  update: "update users set name = 'Jane Doe', email = 'jane@example.com' where id = 1"
};

/**
 * formatSQL 関数のテスト
 */
function testFormatSQL(): void {
  console.log('=== SQL Formatter Test ===');
  
  Object.entries(TEST_SQL_SAMPLES).forEach(([name, sql]) => {
    console.log(`\n--- ${name.toUpperCase()} ---`);
    console.log('Original:');
    console.log(sql);
    console.log('Formatted:');
    console.log(formatSQL(sql));
  });
  
  console.log('\n=== Test Completed ===');
}

// Node.js 環境で直接実行された場合はテストを実行
const nodeProcess = (globalThis as { process?: { argv?: string[] } }).process;
if (nodeProcess?.argv?.[1]?.includes('sql.ts')) {
  testFormatSQL();
}