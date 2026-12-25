import { sql } from "@example/db";

// Where the unread part sits decides what can stand in for it.
export const values = sql`INSERT INTO items (a, b) VALUES `.append(rows);
export const columns = sql`INSERT INTO items (`.append(names).append(sql`) SELECT * FROM tags`);
export const source = sql`INSERT INTO items (a, b) `.append(rows);
export const assigned = sql`UPDATE items SET `.append(pairs);
export const list = sql`SELECT * FROM items WHERE id IN `.append(ids);
export const exists = sql`SELECT * FROM items WHERE EXISTS `.append(query);
export const selected = sql`SELECT `.append(names).append(sql` FROM items WHERE a = 1 AND `).append(more);
export const clause = sql`SELECT * FROM items i `.append(joins).append(sql` WHERE i.a = 1 AND `).append(more);
export const operand = sql`SELECT * FROM items WHERE `.append(more).append(sql` b = 2 AND `).append(more);
export const union = sql`SELECT id FROM items UNION ALL `.append(query);
export const cases = sql`UPDATE items SET a = CASE id `.append(arms).append(sql` END WHERE id IN (SELECT id FROM tags)`);
export const hole = sql`SELECT * FROM items i ${joins} WHERE i.id = `.append(more);

// The unread part is, or finishes, the name: nothing is made up for it.
export const table = sql`SELECT * FROM `.append(name).append(sql` WHERE a = 1`);
export const schema = sql`SELECT * FROM items JOIN public.`.append(name);

export const glued = sql`SELECT * FROM items WHERE id IN (SELECT id FROM events_`.append(month).append(sql`)`);
export const inQuotes = sql`SELECT * FROM items WHERE id IN (SELECT id FROM "events `.append(month).append(sql`")`);
export const qualified = sql`SELECT * FROM items JOIN `.append(name).append(sql`.tags ON a = `).append(more);

// A name that is a common table expression of the joined statement is none.
export const own = sql`WITH page AS (`.append(query).append(sql`) SELECT id FROM page WHERE id IN (SELECT id FROM owners)`);
export const recursive = sql`WITH a AS (SELECT * FROM items), b AS (SELECT * FROM a WHERE `.append(more);

// Words that look like a relation position and are not.
export const extracted = sql`SELECT EXTRACT(year FROM created_at) FROM items WHERE a IS DISTINCT FROM b AND `.append(more);
export const locked = sql`INSERT INTO items (a) VALUES (1) ON CONFLICT (a) DO UPDATE SET `.append(pairs);
export const quoted = sql`SELECT ' FROM quoted_text ' FROM items WHERE -- FROM comment_text
  a = `.append(more);

// Not SQL, and a piece without its start.
export const words = sql`please read FROM the manual AND `.append(more);
export const tail = sql`) SELECT id FROM page WHERE `.append(more);

// Another tag on the same line as a trusted one.
export const other = css`SELECT * FROM styles WHERE `.append(sql`a = 1`);
