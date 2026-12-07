import type { Pool } from "pg";

export async function runLineQuery(db: Pool, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}
