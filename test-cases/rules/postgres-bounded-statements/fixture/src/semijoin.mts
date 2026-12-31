import { read } from "@example/db";
import sql from "sql-template-strings";

export async function inventory(keys: string[]) {
  await read(sql`WITH picked AS MATERIALIZED (SELECT m.id FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE m.id = batch.k)) SELECT id FROM picked`);
  await read(sql`SELECT * FROM m WHERE id IN (SELECT batch.k FROM unnest(${keys}::uuid[]) AS batch(k))`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE batch.k = m.user_id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE batch.k = m.id OR m.ended_at IS NULL)`);
  await read(sql`SELECT * FROM m WHERE NOT EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE batch.k = m.id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE m.ended_at IS NULL)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE coalesce(m.id, m.user_id) = batch.k)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(ARRAY[m.id]) AS batch(k) WHERE batch.k = m.id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT count(*) FROM unnest(${keys}::uuid[]) AS batch(k) WHERE batch.k = m.id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS m(id) WHERE m.id = m.id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE k = k)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE batch.k = public.m.user_id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch WHERE m.id = m.id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE batch.k = m.id UNION ALL SELECT 1)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 WHERE m.id IS NOT NULL)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM m other WHERE other.id = m.id)`);
  await read(sql`SELECT * FROM m WHERE EXISTS (SELECT 1 FROM unnest(${keys}::uuid[]) AS batch(k) WHERE batch.k = m.id)`);
}
