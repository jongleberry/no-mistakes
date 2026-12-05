import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(withTransaction) {
  return withTransaction(pool, async (tx, pending = pool.query("select 1")) => {
    await tx.query("select 1");
    return pending;
  });
}
