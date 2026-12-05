import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(withTransaction) {
  return withTransaction(pool, async (tx = pool.query("select 1")) => {
    return tx.query("select 1");
  });
}
