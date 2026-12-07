import type { Pool } from "pg";

export function* loadLines(db: Pool, id: string) {
  yield db.query("select id from order_lines where order_id = $1", [id]);
}
