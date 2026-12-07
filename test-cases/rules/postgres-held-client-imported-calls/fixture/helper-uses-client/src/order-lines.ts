import type { PoolClient } from "pg";

export async function loadLines(db: PoolClient, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}
