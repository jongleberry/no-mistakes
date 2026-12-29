import { query, sql } from "db";
export async function uploads(batchId: number) {
  await query(sql`SELECT id FROM uploads WHERE batch_id = ${batchId} ORDER BY id`);
}
