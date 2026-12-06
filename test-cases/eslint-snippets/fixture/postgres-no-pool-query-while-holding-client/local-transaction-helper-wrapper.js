import { Pool } from "pg";
import { runTransaction } from "./tx";

const pool = new Pool({ host: "example.invalid" });

function withTransaction(p, cb) {
  return runTransaction(p, cb);
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await withTransaction(pool, async (tx) => tx.query("select 1"));
  } finally {
    client.release();
  }
}
