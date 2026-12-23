import { sql } from "@example/db";

export const tableCte = sql`WITH recent AS (SELECT 1) TABLE recent`;
export const tableUnion = sql`SELECT id FROM items UNION TABLE archived`;
export const insertAlias = sql`INSERT INTO items AS i (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET n = i.n + 1`;
export const attach = sql`ALTER TABLE events ATTACH PARTITION events_old FOR VALUES IN (1)`;
export const detach = sql`ALTER TABLE events DETACH PARTITION events_old`;
export const inherit = sql`ALTER TABLE child INHERIT parent`;
export const noInherit = sql`ALTER TABLE child NO INHERIT parent`;
export const copyQuery = sql`COPY (SELECT * FROM items) TO STDOUT`;
export const explained = sql`EXPLAIN ANALYZE INSERT INTO copies SELECT * FROM items`;
