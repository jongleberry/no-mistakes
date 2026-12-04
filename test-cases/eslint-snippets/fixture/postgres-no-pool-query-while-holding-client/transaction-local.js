import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function loadLines(db, id) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}

export async function loadOrder(id, withTransaction) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(pool, id);
  });
}
