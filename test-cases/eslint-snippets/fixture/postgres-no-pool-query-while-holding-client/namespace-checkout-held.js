import { Pool } from "pg";
import * as db from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

export async function checkoutNamespace(id) {
  const client = await pool.connect();
  try {
    await db.loadHeldLines(pool, id);
    return await db.withTransaction(pool, async (tx) => tx.query("select 1"));
  } finally {
    client.release();
  }
}
