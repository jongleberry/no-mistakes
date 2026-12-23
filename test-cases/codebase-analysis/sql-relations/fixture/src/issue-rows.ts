import { sql } from "@example/db";

// sql: SELECT id FROM items
export const note = "SELECT id FROM items";
export const quoted = sql`SELECT i.id FROM "items" i`;
export const qualified = sql`SELECT i.id FROM public.items i`;
export const builder = () => sql`SELECT id FROM items WHERE deleted_at IS NULL`;
export const join = sql`JOIN items i ON i.id = tags.item_id`;
export const condition = sql`items.deleted_at IS NULL`;
export const shadowed = sql`WITH items AS (SELECT 1 AS id) SELECT id FROM items`;
export const broken = sql`SELEC id FRM items`;
