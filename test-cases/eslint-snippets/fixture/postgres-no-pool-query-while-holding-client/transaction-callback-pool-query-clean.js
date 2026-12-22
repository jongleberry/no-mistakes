import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function queryAfterTxCallbackClean(id, withTransaction) {
  await withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
  });
  await pool.query("insert into order_audit (order_id) values ($1)", [id]);
}
