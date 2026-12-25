import { query, sql } from '@example/db';

// Already reported by executor checks -> must NOT report a duplicate raw-sql-literal
await query('CREATE TABLE items (id int)');
const ddl = 'ALTER TABLE items ADD COLUMN name text';
await query(ddl);
await query(sql`DROP VIEW old_items`);

// Not reported by executor checks (SELECT is allowed) -> MUST report raw-sql-literal once
await query('SELECT id FROM items');

// Same line: first covered by executor check, second is a separate raw SQL literal
await query('CREATE TABLE a (id int)'); const extra = 'SELECT 1';

// Suppressions share postgres-sql-statement-policy
// no-mistakes-disable-next-line postgres-sql-statement-policy
const suppressedNext = 'SELECT id FROM items';
const suppressedLine = 'SELECT 1'; // no-mistakes-disable-line postgres-sql-statement-policy

export { extra, suppressedNext, suppressedLine };
