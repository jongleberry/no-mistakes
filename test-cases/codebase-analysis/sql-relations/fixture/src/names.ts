import { sql } from "@example/db";

export const folded = sql`SELECT 1 FROM Items, "Items", PUBLIC."audit.log"`;
export const scoped = sql`
  SELECT * FROM (WITH items AS (SELECT 1) SELECT * FROM items) AS sub
  JOIN items ON true`;
export const recursive = sql`WITH RECURSIVE tree AS (SELECT id FROM nodes UNION SELECT n.id FROM nodes n JOIN tree t ON t.id = n.parent) SELECT * FROM tree`;
export const insertSelect = sql`INSERT INTO items (id) SELECT id FROM items ON CONFLICT (id) DO UPDATE SET id = excluded.id`;
export const updateFrom = sql`UPDATE items SET n = s.n FROM items s WHERE s.id = items.id`;
export const deleteUsing = sql`DELETE FROM items USING tags WHERE tags.item_id = items.id`;
export const merge = sql`MERGE INTO items USING staged ON staged.id = items.id WHEN MATCHED THEN DELETE`;
export const writingCte = sql`WITH gone AS (DELETE FROM items RETURNING id) INSERT INTO trash SELECT id FROM gone`;
export const cteTarget = sql`WITH items AS (SELECT 1) DELETE FROM items`;
export const truncate = sql`TRUNCATE items, tags`;
export const drop = sql`DROP TABLE IF EXISTS items`;
export const alter = sql`ALTER TABLE items ADD COLUMN n int REFERENCES tags (id)`;
export const into = sql`SELECT id INTO copied FROM items`;
export const createAs = sql`CREATE TABLE copied AS SELECT * FROM items`;
export const explain = sql`EXPLAIN SELECT * FROM items`;
export const analyze = sql`EXPLAIN ANALYZE DELETE FROM items`;
export const lock = sql`LOCK TABLE items`;
export const tableBody = sql`TABLE public.items`;
export const forUpdate = sql`SELECT * FROM items FOR UPDATE`;
export const several = sql`SELECT * FROM items; DELETE FROM tags`;
export const series = sql`SELECT * FROM generate_series(1, 2) AS g(n)`;
export const nested = sql`SELECT items.* FROM items WHERE EXISTS (SELECT 1 FROM tags t WHERE t.item_id = items.id)`;
export const ofAlias = sql`SELECT * FROM items i FOR UPDATE OF i`;
export const ofName = sql`SELECT * FROM items FOR NO KEY UPDATE OF items`;
export const ofShare = sql`SELECT * FROM items i FOR SHARE OF i`;
export const ofKeyShare = sql`SELECT * FROM items i FOR KEY SHARE OF i`;
export const ofSeveral = sql`SELECT * FROM items i JOIN tags t ON t.item_id = i.id FOR UPDATE OF i, t`;
export const ofEach = sql`SELECT * FROM items i, tags t FOR UPDATE OF i FOR SHARE OF t`;
export const ofSubquery = sql`SELECT * FROM (SELECT * FROM items i FOR UPDATE OF i) AS sub`;
export const ofCte = sql`WITH held AS (SELECT * FROM items i FOR NO KEY UPDATE OF i SKIP LOCKED) SELECT * FROM held`;
const locked = sql`FOR KEY SHARE OF i NOWAIT`;
export const ofAppended = sql`SELECT * FROM items i ${locked}`;
