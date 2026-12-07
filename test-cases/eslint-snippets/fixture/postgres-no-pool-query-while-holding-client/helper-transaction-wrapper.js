import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function run(p, withTransaction) {
  return withTransaction(p, async (tx) => tx.query("select 1"));
}

export async function loadOrder(withTransaction) {
  const client = await pool.connect();
  try {
    return await run(pool, withTransaction);
  } finally {
    client.release();
  }
}
