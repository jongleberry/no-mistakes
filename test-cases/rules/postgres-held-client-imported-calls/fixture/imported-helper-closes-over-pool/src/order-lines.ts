import { pool } from "./db";

export async function loadLines(id: string) {
  return pool.query("select id from order_lines where order_id = $1", [id]);
}
