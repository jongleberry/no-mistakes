import { loadLines } from "@example/external-helper";
import { pool } from "./db";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(pool, id);
  });
}
