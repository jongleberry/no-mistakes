import { sql } from "@example/db";

export const joinOn = sql`ON items.id = tags.item_id`;
export const onConflict = sql`ON CONFLICT (id) DO NOTHING`;
export const commentColumn = sql`comment.deleted_at IS NULL`;
export const lockColumn = sql`lock.owner = ${1}`;
export const callColumn = sql`call.ended_at IS NULL AND call.id = ${1}`;
export const copyColumn = sql`copy.id = ${1}`;
export const intoSchema = sql`SELECT * INTO public.snapshot FROM items`;
export const whenAfter = (cond: Fragment) => sql`MERGE INTO items USING tags ON ${cond} WHEN MATCHED THEN DELETE`;
export const doAfter = (cond: Fragment) =>
  sql`INSERT INTO items (id) VALUES (1) ON CONFLICT (id) WHERE ${cond} DO NOTHING`;
