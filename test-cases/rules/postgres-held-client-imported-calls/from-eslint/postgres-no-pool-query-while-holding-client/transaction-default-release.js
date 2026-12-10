import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(withTransaction) {
  return withTransaction(pool, async (tx, pending = tx.release()) => {
    void pending;
    return pool.query("select 1");
  });
}
