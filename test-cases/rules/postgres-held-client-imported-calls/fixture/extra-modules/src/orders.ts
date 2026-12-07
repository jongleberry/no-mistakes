import { withTransaction } from "@example/tx";
import { pool } from "./db";
import { loadLines } from "./order-lines";

export async function loadOrder(id: string) {
  return withTransaction(pool, async (tx: { query: Function }) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(pool, id);
  });
}
