import { pool } from "./db";
import { loadLines } from "./order-lines";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  const load = loadLines.bind(null, pool);
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return load(id);
  });
}
