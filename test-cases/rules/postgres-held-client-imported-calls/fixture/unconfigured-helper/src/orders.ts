import { pool } from "./db";
import { loadLines } from "./order-lines";
import { otherTransaction } from "./other-tx";

export async function loadOrder(id: string) {
  return otherTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(pool, id);
  });
}
