import { pool } from "./db";
import { loadLines } from "./order-lines";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    // no-mistakes-disable-next-line postgres-held-client-imported-calls
    await loadLines(pool, id);
    return loadLines(pool, id); // no-mistakes-disable-line postgres-held-client-imported-calls
  });
}
