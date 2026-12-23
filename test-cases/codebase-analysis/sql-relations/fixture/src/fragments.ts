import { sql } from "@example/db";

export const where = sql`WHERE items.deleted_at IS NULL`;
export const and = sql`AND public.items.n > ${1}`;
export const bare = sql`items.id = ${1} OR tags.id = ${2}`;
export const exists = sql`EXISTS (SELECT 1 FROM tags t WHERE t.item_id = items.id)`;
export const order = sql`ORDER BY items.created_at DESC`;
export const sortKey = sql`items.created_at DESC`;
export const group = sql`GROUP BY i.kind`;
export const paging = sql` LIMIT ${1} OFFSET ${2}`;
export const columns = sql`items.id, items.name AS title`;
export const union = sql`UNION ALL SELECT id FROM archived`;
export const comma = sql`, (${1}, ${2})`;
export const tuple = sql`(${1}, ${2})`;
export const cte = sql`recent AS (SELECT * FROM events)`;
export const from = sql`FROM items i`;
export const direction = sql`DESC`;
export const empty = sql``;
export const values = sql`SELECT * FROM items WHERE id = ${1} AND name ILIKE ${"%"} LIMIT ${2}`;
export const casted = sql`${1}::uuid`;
export const quotedHole = sql`SELECT * FROM items WHERE name LIKE '%${"a"}%'`;

export const tableName = sql`items`;
export const tableAlias = sql`items i`;
export const words = sql`hello world`;
export const nothing = sql`${1}`;
export const invalid = sql`SELEC * FROM items`;
export const unclosed = sql`SELECT 'items FROM items`;
