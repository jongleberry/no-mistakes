import type { Pool } from "pg";
import { pool } from "./db";
import { withTransaction } from "./tx";

async function loadLines(db: Pool, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}

export async function loadOrder(id: string) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(pool, id);
  });
}
