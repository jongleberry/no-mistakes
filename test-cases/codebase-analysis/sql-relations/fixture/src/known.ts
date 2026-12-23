import { sql } from "@example/db";

const where = sql` WHERE id = ${1}`;
export const glued = sql`SELECT * FROM items${where}`;

const base = sql`SELECT * FROM tags t`;
export const joined = sql`${base} JOIN items i ON i.id = t.item_id`;
export const condition = sql`${base} WHERE t.id = 1`;
