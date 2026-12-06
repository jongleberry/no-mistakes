import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id, withTransaction) {
  return withTransaction(pool, async (tx) => {
    return tx.query("select id from orders where id = $1", [id]);
  });
}
